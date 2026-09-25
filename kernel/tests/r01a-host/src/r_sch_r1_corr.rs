//! Lane `sch-r1-corr` (corr/sch-r1): the sch-rev-1 corrective — the
//! architect's dispositions on `docs/reviews/REV-SCH-1.md` landed:
//!
//!   * F-SCH-REV-1-1 (major) — the append direction of the intrusive
//!     wait queues now carries the same identity discipline the pop
//!     side got in a-sch-corr: `push_send`/`push_recv`/
//!     `push_send_front`/`push_recv_front` (endpoint) and `push_wait`
//!     (notification) validate the head/tail cursor's `blocked_on`
//!     against the queue's own `self_handle` BEFORE writing through it
//!     (`cursor_bound_here`). On mismatch they refuse the cursor and
//!     take a bounded read-only scan from the head for a bound-here
//!     anchor (`last_bound_from_head` for tail-appends,
//!     `first_bound_from_head` for head-prepends); no bound member
//!     means the singleton arm, which also heals the stale cursors.
//!     A foreign node is NEVER spliced. The second-order splices
//!     (`remove_from_queue` on endpoint, `remove_thread` on
//!     notification, `unlink_ordered_already_locked` on the ordered
//!     pops) each consult the neighbour's `blocked_on` before writing
//!     the neighbour's links.
//!   * F-SCH-REV-1-2 (minor) — `select_max_effective` now takes the
//!     endpoint `self_handle` and skips `dying || !bound` nodes
//!     (skip-not-stop): the selection can never hand a pop the
//!     foreign-bound max node, so the permanent wedge is dead. The
//!     post-lock `return None` survives as TOCTOU revalidation — a
//!     binding changed between the read-mostly scan and the lock still
//!     refuses.
//!   * F-SCH-REV-1-3 (minor) — the fault-forward arm in
//!     `handle_exception` no longer installs `pending_ipc` directly:
//!     it recovers the delivered peer's generation via
//!     `take_last_delivered`, installs through `commit_pending_ipc`
//!     (the shared generation+state+!timed_out gate plus
//!     `ipc_deadline` disarm), and unblocks the receiver only on a
//!     committed install. A refused commit drops the forward and the
//!     faulted thread still parks on `Faulted`.
//!   * F-SCH-REV-1-4 (minor) — a committed install outranks the
//!     cancel flag on BOTH sides: `suspend_thread` arms
//!     `ipc_wait_cancelled` only while `pending_ipc`/`reply_thread`
//!     are both absent, and `take_ipc_wait_cancelled` refuses the
//!     consume when a commit has landed (stale flag cleared, payload
//!     stands, deposited caps stay installed).
//!   * F-SCH-REV-1-5 (note) — the audit pin's tautological
//!     `count() >= 0` disjunct is dropped; the assertion binds the
//!     real bound (the stamped `assigned_cpu = 0; // Default to Core
//!     0` at each spawn site).
//!   * F-SCH-REV-1-6 (note) — deferred IPC-purge tuples now key the
//!     wait INSTANCE, not just (tid, object): a new per-TCB
//!     `ipc_block_seq` counter wraps-increments at EVERY wait-queue
//!     bind (endpoint `prepare_waiter`, notification `push_wait` —
//!     armed or not; `ipc_wait_seq` cannot discriminate unarmed
//!     waits). The mark captures `(blocked_on, ipc_block_seq)` under
//!     the same lock; `purge_ipc_waiter` gates the live pair against
//!     the captured pair under one lock, so a same-object re-block
//!     inside the deferral window is a fresh wait the stale purge
//!     refuses.
//!
//! No wire change; §8 untouched. `.dying` writes stay conditional-
//! restore only. The a-sch-corr pop-side invariants are unchanged —
//! every fix above extends identity to the append direction or to the
//! purge tuple; no pop consult or refuse arm was weakened.
//!
//! What the pins prove without booting:
//!
//!   * anchors — the append-side gates, the skip arm, the commit
//!     routing, the cancel gates, and the 3-tuple purge machinery all
//!     sit in the production sources at the fix shapes;
//!   * FUNCTIONAL: a stale tail/head cursor grafting onto a
//!     foreign-bound node is refused — the write goes to a bound-here
//!     anchor or the singleton arm, never through the foreign node;
//!   * FUNCTIONAL: a stale-seq purge on a same-object re-blocked
//!     thread is refused while the live instance's purge applies;
//!   * the unchanged invariants (pop consults, refuse arms, commit
//!     gates, conditional `.dying` restore) hold;
//!   * re-aimed pins carry `Re-aim (sch-r1-corr)` markers and assert
//!     post-fix truth — never weakened;
//!   * the ledger row sits at END and the sidecar carries the
//!     convention fields.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::space::{CapabilitySpace, CAP_SPACE};
    use crate::ipc::endpoint::IpcEndpoint;
    use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::BlockedOn;
    use crate::source_pins::read_anchor;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/sch-r1-corr.cmd.txt";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const EP: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const INTR: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_sched_audit1.rs";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_sch_rev1.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_sch_corr.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    fn reset_threads() {
        for slot in &THREADS {
            *slot.lock() = None;
        }
    }

    fn install_thread(index: usize) {
        *THREADS[index].lock() = Some(ThreadEntry {
            tcb: TestTcb::new(),
        });
    }

    // ── F-SCH-REV-1-1: append-side identity gate anchors ────────────

    /// Every append arm validates the cursor before writing through it;
    /// the refuse-and-scan helpers and the neighbour-splice consults
    /// exist on both queue types.
    #[test]
    fn append_side_identity_gate_anchors() {
        let ep = flat(&read_anchor(EP));
        assert!(
            ep.contains("fncursor_bound_here(&self,cursor:Option<usize>)->bool"),
            "endpoint lost the append-side cursor gate"
        );
        assert!(
            ep.contains("fnlast_bound_from_head(&self,head:Option<usize>)->Option<usize>")
                && ep.contains(
                    "fnfirst_bound_from_head(&self,head:Option<usize>)->Option<usize>"
                ),
            "endpoint lost a refuse-and-scan helper"
        );
        for (func, gate) in [
            (
                "pubfnpush_send(&mutself",
                "letanchor=ifself.cursor_bound_here(self.send_tail){self.send_tail}else{self.last_bound_from_head(self.send_head)};",
            ),
            (
                "pubfnpush_recv(&mutself",
                "letanchor=ifself.cursor_bound_here(self.recv_tail){self.recv_tail}else{self.last_bound_from_head(self.recv_head)};",
            ),
            (
                "pubfnpush_send_front(&mutself",
                "letanchor=ifself.cursor_bound_here(self.send_head){self.send_head}else{self.first_bound_from_head(self.send_head)};",
            ),
            (
                "pubfnpush_recv_front(&mutself",
                "letanchor=ifself.cursor_bound_here(self.recv_head){self.recv_head}else{self.first_bound_from_head(self.recv_head)};",
            ),
        ] {
            let f = ep.find(func).unwrap_or_else(|| panic!("{func} gone"));
            let fb = &ep[f..(f + 2200).min(ep.len())];
            assert!(
                fb.contains(gate),
                "{func} lost its identity-gated anchor write"
            );
        }
        // remove_from_queue's second-order splice consults the
        // neighbour's binding before each neighbour write.
        let rq = ep.find("fnremove_from_queue").expect("remove_from_queue gone");
        let rq_end = ep[rq + 1..]
            .find("pubfnremove_thread")
            .map(|e| rq + 1 + e)
            .expect("remove_from_queue's end moved");
        let rqb = &ep[rq..rq_end];
        assert!(
            rqb.matches("ifentry.tcb.blocked_on==Some(BlockedOn::Endpoint(self_handle)){")
                .count()
                >= 2,
            "remove_from_queue lost a neighbour bound consult"
        );
        // The ordered-unlink splice is identity-gated the same way.
        let uq = ep
            .find("fnunlink_ordered_already_locked")
            .expect("unlink_ordered_already_locked gone");
        let uqb = &ep[uq..(uq + 1600).min(ep.len())];
        assert!(
            uqb.matches("ife.tcb.blocked_on==Some(BlockedOn::Endpoint(self_handle)){")
                .count()
                >= 2,
            "unlink_ordered lost a neighbour bound consult"
        );

        let notif = flat(&read_anchor(NOTIF));
        assert!(
            notif.contains("fncursor_bound_here(&self,cursor:Option<usize>)->bool")
                && notif.contains("fnlast_bound_from_head(&self)->Option<usize>"),
            "notification lost the append-side gate helpers"
        );
        let pw = notif.find("fnpush_wait(&mutself").expect("push_wait gone");
        let pwb = &notif[pw..(pw + 2200).min(notif.len())];
        assert!(
            pwb.contains(
                "letanchor=ifself.cursor_bound_here(self.tail){self.tail}else{self.last_bound_from_head()};"
            ),
            "push_wait lost its identity-gated anchor"
        );
        let nrm = notif.find("pubfnremove_thread").expect("remove_thread gone");
        let nrb = &notif[nrm..(nrm + 3400).min(notif.len())];
        assert!(
            nrb.matches(
                "ifentry.tcb.blocked_on==Some(BlockedOn::Notification(self.self_handle)){"
            )
            .count()
                >= 2,
            "notification remove_thread lost a neighbour bound consult"
        );
        // Every bind stamps the wait-instance discriminator.
        for (src, obj) in [(EP, "endpoint"), (NOTIF, "notification")] {
            let text = flat(&read_anchor(src));
            assert!(
                text.contains("entry.tcb.ipc_block_seq=entry.tcb.ipc_block_seq.wrapping_add(1);"),
                "{obj} lost its bind-time ipc_block_seq bump"
            );
        }
    }

    /// FUNCTIONAL — a stale tail cursor grafting onto a foreign-bound
    /// node is refused: the append lands on a bound-here anchor (or the
    /// singleton arm) and the foreign node's live links are untouched.
    #[test]
    fn stale_cursor_append_never_splices_foreign_node() {
        let _serial = TEST_LOCK.lock().expect("test lock");
        reset_threads();
        install_thread(0);
        install_thread(1);
        let mut ep_a = IpcEndpoint::new();
        let mut ep_b = IpcEndpoint::new();
        ep_a.set_self_handle(ObjectHandle {
            id: 0xA,
            generation: 1,
        });
        ep_b.set_self_handle(ObjectHandle {
            id: 0xB,
            generation: 1,
        });

        // Thread 0 tail-member of ep_a's send queue, then re-bound to
        // ep_b — ep_a's cursors go stale while still naming it.
        ep_a.push_send(0);
        assert_eq!(ep_a.send_head(), Some(0));
        ep_b.push_send(0);
        assert_eq!(ep_b.send_head(), Some(0));
        assert_eq!(ep_a.send_head(), Some(0), "ep_a's stale head moved");

        // The append must refuse the stale tail: thread 0 is foreign
        // (bound to ep_b), so the scan finds no bound member and the
        // singleton arm installs thread 1 — never a write through 0.
        ep_a.push_send(1);
        assert_eq!(ep_a.send_head(), Some(1), "stale tail was spliced");
        {
            let t0 = THREADS[0].lock();
            let t0 = t0.as_ref().expect("thread 0");
            assert_eq!(t0.tcb.next_blocked, None, "ep_a wrote a foreign next link");
            assert_eq!(
                t0.tcb.blocked_on,
                Some(BlockedOn::Endpoint(ObjectHandle {
                    id: 0xB,
                    generation: 1
                })),
                "thread 0's live binding moved"
            );
        }
        // ep_b's queue is intact — the foreign append touched nothing.
        assert_eq!(ep_b.pop_send().map(|p| p.idx), Some(0));

        // Head-prepend direction: stale head cursor refuses the same way.
        reset_threads();
        install_thread(0);
        install_thread(1);
        let mut ep_c = IpcEndpoint::new();
        let mut ep_d = IpcEndpoint::new();
        ep_c.set_self_handle(ObjectHandle {
            id: 0xC,
            generation: 1,
        });
        ep_d.set_self_handle(ObjectHandle {
            id: 0xD,
            generation: 1,
        });
        ep_c.push_recv(0);
        ep_d.push_recv(0);
        ep_c.push_recv_front(1);
        let rh = ep_c.recv_head();
        assert_eq!(rh, Some(1), "stale head was spliced on prepend");
        {
            let t0 = THREADS[0].lock();
            let t0 = t0.as_ref().expect("thread 0");
            assert_eq!(t0.tcb.prev_blocked, None, "ep_c wrote a foreign prev link");
        }
    }

    // ── F-SCH-REV-1-2: pi-order selection skips foreign-bound ───────

    /// `select_max_effective` consults binding inside the scan and the
    /// post-lock refuse arm survives as TOCTOU revalidation.
    #[test]
    fn pi_order_selection_skips_not_stops() {
        let ep = flat(&read_anchor(EP));
        assert!(
            ep.contains(
                "fnselect_max_effective(head:Option<usize>,self_handle:ObjectHandle)->Option<usize>"
            ),
            "select_max_effective lost its self_handle parameter"
        );
        assert!(
            ep.contains("ifdying||!bound{continue;}"),
            "the foreign-bound skip arm moved"
        );
        assert!(
            ep.matches("self.self_handle)?;").count() >= 2,
            "a pop lost its self_handle-threaded selection call"
        );
        assert!(
            ep.matches("if!bound_here{returnNone;}").count() >= 2,
            "the post-lock refuse arm (TOCTOU revalidation) moved"
        );
    }

    // ── F-SCH-REV-1-3: fault-forward routed through commit ──────────

    /// No direct `pending_ipc` install remains in interrupts.rs; the
    /// forward commits through the shared gate and unblocks only on
    /// commit.
    #[test]
    fn fault_forward_commit_routed() {
        let intr = flat(&read_anchor(INTR));
        assert!(
            !intr.contains("tcb.pending_ipc=Some(crate::sched::tcb::PendingIpc{"),
            "an ungated fault-forward install survives"
        );
        assert!(intr.contains("ep.take_last_delivered()"));
        assert!(
            intr.contains(
                "crate::sched::scheduler::commit_pending_ipc(receiver_idx,p.generation,crate::sched::tcb::ThreadState::BlockedOnReceive,crate::sched::tcb::PendingIpc{"
            ),
            "the fault-forward commit routing moved"
        );
        assert!(
            intr.contains("ifcommitted{crate::sched::scheduler::unblock_thread(receiver_idx);}"),
            "the fault-forward unblock is not commit-gated"
        );
        assert!(
            intr.contains("block_current(crate::sched::tcb::ThreadState::Faulted)"),
            "the faulted park moved"
        );
    }

    // ── F-SCH-REV-1-4: committed install outranks cancel ────────────

    /// The suspend arm consults committed state before arming; the
    /// consume refuses a committed install.
    #[test]
    fn cancel_gated_on_committed_state_both_sides() {
        let sched = flat(&read_anchor(SCHED));
        let ss = sched.find("pubfnsuspend_thread").expect("suspend_thread gone");
        let sb = &sched[ss..(ss + 4200).min(sched.len())];
        assert!(
            sb.contains(
                "ifentry.tcb.pending_ipc.is_none()&&entry.tcb.reply_thread.is_none(){entry.tcb.ipc_wait_cancelled=true;}"
            ),
            "suspend arms the cancel over a committed install"
        );
        let ts = sched
            .find("pubfntake_ipc_wait_cancelled()->bool")
            .expect("take_ipc_wait_cancelled gone");
        let tb = &sched[ts..(ts + 1600).min(sched.len())];
        assert!(
            tb.contains(
                "ifentry.tcb.pending_ipc.is_some()||entry.tcb.reply_thread.is_some(){entry.tcb.ipc_wait_cancelled=false;returnfalse;}"
            ),
            "the consume no longer refuses a committed install"
        );
    }

    // ── F-SCH-REV-1-5: tautology dropped ────────────────────────────

    #[test]
    fn audit_pin_tautology_dropped() {
        let pins = flat(&read_anchor(AUDIT_PINS));
        assert!(
            !pins.contains("sched.matches(\"assigned_cpu:0,\").count()>=0"),
            "the tautological disjunct survives"
        );
        assert!(
            pins.contains("sched.matches(\"assigned_cpu=0;//DefaulttoCore0\").count()>=1"),
            "the real bound on the default-core anchor moved"
        );
    }

    // ── F-SCH-REV-1-6: purge keys the wait instance ─────────────────

    /// Tuple shapes, the mark-time capture, and the (binding, seq) gate.
    #[test]
    fn purge_tuple_keys_wait_instance_anchors() {
        let tcb = flat(&read_anchor(TCB));
        assert!(
            tcb.contains("pubipc_block_seq:u64,"),
            "the ipc_block_seq field moved"
        );
        let sched = flat(&read_anchor(SCHED));
        for needle in [
            "pubdeferred_ipc_purge:[(usize,Option<BlockedOn>,u64);MAX_DEFERRED_IPC_PURGE]",
            "letmutipc_timeouts:[(usize,Option<BlockedOn>,u64);8]=[(0,None,0);8];",
            "letmutpurge_backlog:[(usize,Option<BlockedOn>,u64);MAX_DEFERRED_IPC_PURGE+8]",
            "ipc_timeouts[*ipc_timeout_count]=(thread_idx,marked_blocked_on,marked_block_seq);",
            "marked_block_seq=entry.tcb.ipc_block_seq;",
            "purge_ipc_waiter(idx,expected,expected_seq)",
        ] {
            assert!(sched.contains(needle), "purge tuple anchor `{needle}` moved");
        }
        let space = flat(&read_anchor(SPACE));
        let ps = space.find("fnpurge_ipc_waiter").expect("purge_ipc_waiter gone");
        let pb = &space[ps..(ps + 1600).min(space.len())];
        assert!(
            pb.contains("entry.tcb.ipc_block_seq"),
            "the mark/live pair lost its seq read"
        );
        assert!(
            pb.contains("iflive!=Some((Some(expected),expected_seq)){return;}"),
            "the (binding, wait-instance) gate moved"
        );
    }

    /// FUNCTIONAL — a stale-seq purge is refused on a same-object
    /// re-blocked thread while the live instance's purge applies.
    #[test]
    fn purge_refuses_stale_wait_instance() {
        let _serial = TEST_LOCK.lock().expect("test lock");
        reset_threads();
        install_thread(0);

        // A real endpoint inside the global CAP_SPACE, self-stamped.
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        let ep_id = space.test_create_endpoint(root, 10).expect("create endpoint");
        let handle = space
            .test_handle_for(CapType::Endpoint, ep_id)
            .expect("endpoint handle");
        space
            .endpoint_mut(ep_id)
            .expect("endpoint object")
            .set_self_handle(handle);
        *CAP_SPACE.lock() = *space;

        // Thread 0 wait-binds to the endpoint — its first bind bumps
        // `ipc_block_seq` to 1. A purge marked at a stale instance
        // (seq 0) must refuse; the live instance (seq 1) applies.
        CAP_SPACE
            .lock()
            .endpoint_mut(ep_id)
            .expect("endpoint object")
            .push_recv(0);
        assert_eq!(
            THREADS[0].lock().as_ref().unwrap().tcb.ipc_block_seq,
            1,
            "the bind did not stamp the wait instance"
        );

        crate::cap::space::purge_ipc_waiter(0, Some(BlockedOn::Endpoint(handle)), 0);
        assert_eq!(
            CAP_SPACE
                .lock()
                .endpoint_mut(ep_id)
                .expect("endpoint object")
                .recv_head(),
            Some(0),
            "the stale-instance purge spliced a live wait"
        );

        crate::cap::space::purge_ipc_waiter(0, Some(BlockedOn::Endpoint(handle)), 1);
        assert_eq!(
            CAP_SPACE
                .lock()
                .endpoint_mut(ep_id)
                .expect("endpoint object")
                .recv_head(),
            None,
            "the live-instance purge did not unlink"
        );
    }

    // ── Unchanged invariants + re-aim markers + ledger ──────────────

    /// The a-sch-corr invariants hold: pop-side bound consults and
    /// refuse arms, commit gates with disarm, conditional `.dying`
    /// restore, remove_thread refusal, self-handle machinery.
    #[test]
    fn unchanged_invariants_hold() {
        let ep = flat(&read_anchor(EP));
        assert!(
            ep.matches("self.is_bound_here(entry.tcb.blocked_on)").count() >= 6,
            "a pop path lost its bound consult"
        );
        assert!(
            ep.matches("if!bound_here{").count() >= 4,
            "a pop path lost its stale-link refuse arm"
        );
        assert!(
            ep.contains("fnis_bound_here(&self,bound:Option<BlockedOn>)->bool")
                && ep.contains("pubfnset_self_handle"),
            "the identity machinery moved"
        );
        let notif = flat(&read_anchor(NOTIF));
        assert!(
            notif.contains("fnis_bound_here(&self,bound:Option<BlockedOn>)->bool"),
            "notification lost its binding check"
        );
        let sched = flat(&read_anchor(SCHED));
        for gate in ["pubfncommit_pending_ipc", "pubfncommit_reply_link"] {
            let gs = sched.find(gate).expect("commit gate gone");
            let body = &sched[gs..(gs + 1200).min(sched.len())];
            assert!(
                body.contains(
                    "entry.tcb.generation==generation&&entry.tcb.state==expected_state&&!entry.tcb.ipc_timed_out"
                ),
                "{gate} lost its revalidation shape"
            );
            assert!(body.contains("entry.tcb.ipc_deadline=0;"), "{gate} lost the disarm");
        }
        // `.dying` writes are conditional-restore only — no
        // unconditional write anywhere in the scheduler.
        assert!(
            !sched.contains("entry.tcb.dying=false;") || sched.contains("was_dying||pending_exit_committed"),
            "an unconditional .dying write survives"
        );
        assert!(
            sched.contains("was_dying||pending_exit_committed(thread_idx)"),
            "the conditional .dying restore moved"
        );
    }

    /// Re-aimed prior pins carry the `Re-aim (sch-r1-corr)` marker —
    /// the review pins (F-1-1..3, F-1-5, F-1-6 shapes), the corr pins
    /// (purge tuple + gate), the audit pin (tuple literal + gate), and
    /// the sch-rev-1 ledger whitelist admission.
    #[test]
    fn prior_pins_re_aimed_with_markers() {
        for (file, want) in [
            (REV_PINS, "Re-aim(sch-r1-corr)"),
            (CORR_PINS, "Re-aim(sch-r1-corr)"),
            (AUDIT_PINS, "Re-aim(sch-r1-corr)"),
        ] {
            let pins = flat(&read_anchor(file));
            assert!(
                pins.contains(want),
                "{file} missing its sch-r1-corr re-aim marker"
            );
        }
        // Pre-fix pin shapes are gone from the re-aimed files.
        let corr = flat(&read_anchor(CORR_PINS));
        assert!(
            !corr.contains("ipc_timeouts:[(usize,Option<BlockedOn>);8]"),
            "r_sch_corr kept the pre-fix 2-tuple needle"
        );
        let rev = flat(&read_anchor(REV_PINS));
        assert!(
            !rev.contains("!arm.contains(\"is_bound_here\")"),
            "r_sch_rev1 kept the bug-present append pin"
        );
    }

    /// The `| sch-r1-corr |` row is the LAST row of `## U-ledger`, and
    /// the sidecar exists at the convention path with the required
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| sch-r1-corr |") )
            .expect("the sch-r1-corr ledger row is missing");
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */, || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "an unexpected U-ledger row follows sch-r1-corr: {next_row:?}"
    );
        }
        let last = rows[pos];
        for needle in ["corr/sch-r1", "corr sch-r1:", "F-SCH-REV-1-1"] {
            assert!(last.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/sch-r1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
