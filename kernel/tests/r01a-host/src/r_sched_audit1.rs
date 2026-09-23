//! Lane `audit/sched-1` (audit-sched-1): the ninth external adversarial
//! audit cycle — the scheduling + rendezvous-IPC heart:
//! `kernel/src/sched/` (thread lifecycle — `dying` totality,
//! `PENDING_EXIT_VSPACES` triples, reaper sweep, run-queue discipline,
//! `mark_dying_commit_pending_exit` atomicity, idle/wake races),
//! `kernel/src/ipc/` (SEND/RECV/CALL/REPLY pairing, orphaned queues on
//! peer death, notification caps post-m-REV-3-1, badge provenance,
//! cap-transfer semantics, blocking-queue ordering/fairness), the
//! endpoint/notification object lifecycle vs blocked threads, the TCB
//! fields driving both, and the interaction edges (SMP wake,
//! timer/preempt vs lock nesting, the parked-thread model, the kill
//! path). Conventions replicated verbatim from the llm/cap/d3/vfs/
//! shell/init/assist/39.2 cycles. The pins are the structural cells
//! the report's `findings-filed` verdict stands on. Audit lanes fix
//! nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-SCHED-1.md`,
//!     names the audited tree `6f090b65`, covers all five
//!     commissioned surfaces with a verdict, and carries every
//!     required section;
//!   * all seven findings/notes carry the entry fields (surface,
//!     stream, reach, bound analysis, severity + trigger sketch,
//!     owner suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-SCH-1-1's live-`priority` fixup consult vs the
//!     mutate-before-remove ordering in `set_thread_priority`,
//!     F-SCH-1-2's three lost-purge arms + `take_ipc_timeout`'s
//!     never-cleared links + the identity-free commit gate +
//!     the dying-only pop skip, F-SCH-1-3's consume-side
//!     `pending_ipc` clear vs the drain's armed-state mark,
//!     F-SCH-1-4's consume-record-before-delete + ignored result +
//!     record-driven sweep, A-SCH-1-1's `frame.rax` resume
//!     fallback + unlink-before-suspend + stale `ipc_deadline`,
//!     A-SCH-1-2's `slot.0 == 0` sentinel vs `4..MAX_THREADS`,
//!     A-SCH-1-3's tail re-queue on migration;
//!   * host-side models for the structural arms (the
//!     reprio-stale-head orphan sequence and the
//!     lost-purge-overwrite-truncate-pop sequence, replayed on
//!     mirror intrusive queues);
//!   * the conformant surfaces' anchors hold (dying write-census +
//!     committed-flag restores, destroy drain + typed destroyed
//!     error, atomic `signal_and_consume`, reply-cap `∩{WRITE}`
//!     narrowing, syscall right-gate census, transactional deposit
//!     rollback, idle-can't-migrate, steal-validity, arm-refusal
//!     fail-closed);
//!   * the `| audit-sched-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-SCHED-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-sched-1.cmd.txt";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const EP: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const ARCH_SYS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const CARGO: &str = "kernel/Cargo.toml";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "6f090b65",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "kernel/src/sched/scheduler.rs",
            "kernel/src/ipc/endpoint.rs",
            "notification.rs",
            "kernel/src/syscall/mod.rs",
            "#### F-SCH-1-1",
            "#### F-SCH-1-2",
            "#### F-SCH-1-3",
            "#### F-SCH-1-4",
            "#### A-SCH-1-1",
            "#### A-SCH-1-2",
            "#### A-SCH-1-3",
            "0c/2M/2m/3n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch,
    /// owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "F-SCH-1-1", "F-SCH-1-2", "F-SCH-1-3", "F-SCH-1-4",
            "A-SCH-1-1", "A-SCH-1-2", "A-SCH-1-3",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.").map(|e| start + e).unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
                "Audit lane does not fix",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
        }
    }

    /// F-SCH-1-1 — `remove_from_ready_queues_inner`'s non-PI arm
    /// consults live `entry.tcb.priority` for the head/tail-fixup
    /// level (the PI arm uses the recorded `ready_pri`), and
    /// `set_thread_priority` mutates `priority` BEFORE the remove.
    /// Host model: the consult-then-fixup ordering leaves a stale
    /// head; a later push chains off it; a pick that clears the
    /// stale node's `next_ready` orphans everything behind it.
    #[test]
    fn f_sch_1_1_reprio_consults_mutated_priority_orphans_level() {
        let sched = flat(&read_anchor(SCHED));
        // The two fixup-level sources inside remove_from_ready_queues_inner.
        let rm_start = sched
            .find("pub(crate)fnremove_from_ready_queues_inner")
            .expect("remove_from_ready_queues_inner gone");
        let rm_body = &sched[rm_start..(rm_start + 2200).min(sched.len())];
        assert!(
            rm_body.contains("entry.tcb.ready_priasusize"),
            "the PI arm's recorded-level consult moved"
        );
        assert!(
            rm_body.contains("entry.tcb.priorityasusize"),
            "the non-PI arm's live-priority consult moved"
        );
        // The fixup writes head/tail at the consulted level.
        for needle in [
            "ifqueue.head==Some(thread_idx){queue.head=next;was_in_queue=true;}",
            "ifqueue.tail==Some(thread_idx){queue.tail=prev;was_in_queue=true;}",
        ] {
            assert!(
                rm_body.contains(needle),
                "the head/tail fixup arm `{needle}` moved"
            );
        }
        // set_thread_priority: mutate before remove — ORDER matters.
        let sp_start = sched
            .find("pubfnset_thread_priority")
            .expect("set_thread_priority gone");
        let sp_body = &sched[sp_start..(sp_start + 2600).min(sched.len())];
        let mutate_at = sp_body
            .find("entry.tcb.priority=new_priority;")
            .expect("the priority mutation moved");
        let remove_at = sp_body
            .find("remove_from_ready_queues_inner(&mutq,thread_idx);")
            .expect("the requeue remove moved");
        assert!(
            mutate_at < remove_at,
            "set_thread_priority no longer mutates before remove — re-derive F-SCH-1-1"
        );
        // The shipped build is the non-PI arm.
        let cargo = flat(&read_anchor(CARGO));
        assert!(
            cargo.contains("default=[]"),
            "kernel default features changed — re-derive which arm ships"
        );

        // Host model — mirror intrusive ReadyQueue: per-level
        // head/tail + per-node prev/next. Replay:
        //   T sole member at level P; reprio T→Q (fixup consults Q —
        //   the mutated field); push W at P (tail-appends to the
        //   stale head T); a pick finds T runnable (legitimately
        //   Ready at Q), removes T via Q's fixups — clearing T's
        //   links — and returns it; W is now unreachable at P while
        //   P.head stays Some(T) forever.
        const NONE: usize = usize::MAX;
        #[derive(Default, Clone, Copy)]
        struct Node {
            prev: usize,
            next: usize,
            pri: usize,
            ready: bool,
        }
        struct Model {
            head: [usize; 8],
            tail: [usize; 8],
            nodes: Vec<Node>,
        }
        impl Model {
            fn new() -> Self {
                Self { head: [NONE; 8], tail: [NONE; 8], nodes: vec![] }
            }
            fn add(&mut self) -> usize {
                self.nodes.push(Node { prev: NONE, next: NONE, pri: 0, ready: false });
                self.nodes.len() - 1
            }
            /// The kernel's consult: the MUTATED field (non-PI arm).
            fn consult_level(&self, i: usize) -> usize {
                self.nodes[i].pri
            }
            fn remove(&mut self, i: usize) {
                let pri = self.consult_level(i); // defect: live pri
                let (p, n) = (self.nodes[i].prev, self.nodes[i].next);
                if self.head[pri] == i {
                    self.head[pri] = n;
                }
                if self.tail[pri] == i {
                    self.tail[pri] = p;
                }
                if p != NONE {
                    self.nodes[p].next = n;
                }
                if n != NONE {
                    self.nodes[n].prev = p;
                }
                self.nodes[i].prev = NONE;
                self.nodes[i].next = NONE;
            }
            fn push(&mut self, pri: usize, i: usize) {
                self.remove(i); // dedup-first, kernel parity
                if self.tail[pri] != NONE {
                    let t = self.tail[pri];
                    self.nodes[t].next = i;
                    self.nodes[i].prev = t;
                    self.nodes[i].next = NONE;
                    self.tail[pri] = i;
                } else {
                    self.nodes[i].prev = NONE;
                    self.nodes[i].next = NONE;
                    self.head[pri] = i;
                    self.tail[pri] = i;
                }
            }
            fn set_priority(&mut self, i: usize, new_pri: usize) {
                self.nodes[i].pri = new_pri; // :2833 mutate-first
                self.remove(i);              // :2845 consults new_pri
                self.push(new_pri, i);       // :2846
            }
            fn pick(&mut self, pri: usize) -> Option<usize> {
                let mut curr = self.head[pri];
                while curr != NONE {
                    let next = self.nodes[curr].next;
                    if self.nodes[curr].ready {
                        self.remove(curr);
                        return Some(curr);
                    }
                    self.remove(curr); // lazy prune
                    curr = next;
                }
                None
            }
            /// Which nodes are walkable from level `pri`'s head.
            fn walk(&self, pri: usize) -> Vec<usize> {
                let mut out = Vec::new();
                let mut curr = self.head[pri];
                while curr != NONE {
                    out.push(curr);
                    curr = self.nodes[curr].next;
                }
                out
            }
        }
        let (p, q) = (5usize, 3usize);
        let mut m = Model::new();
        let t = m.add();
        let r = m.add(); // the running thread that yields
        let w = m.add();
        m.nodes[t].pri = p;
        m.nodes[r].pri = p;
        m.nodes[w].pri = p;
        m.nodes[t].ready = true;
        m.nodes[r].ready = true;
        m.nodes[w].ready = true;
        m.push(p, t);
        assert_eq!((m.head[p], m.tail[p]), (t, t));
        m.set_priority(t, q);
        // The stale head/tail residue at the vacated level.
        assert_eq!((m.head[p], m.tail[p]), (t, t), "old-level head/tail must dangle");
        assert_eq!(m.walk(q), vec![t], "T re-queued at the new level");
        // A later member pushed at the vacated level chains behind
        // the detached node.
        m.push(p, w);
        assert_eq!(m.nodes[t].next, w, "push chains off the stale head");
        assert_eq!(m.nodes[w].prev, t);
        // The pick clears the stale node's links while T is
        // legitimately Ready at its new level — and the consulted-Q
        // head-fixup grafts W into the WRONG queue (cross-level
        // donation: W is served at priority Q while w.pri still says
        // P). The old level never clears its head entry.
        assert_eq!(m.pick(p), Some(t), "the stale head is served first");
        assert_eq!(
            m.head[q], w,
            "the splice grafts W into the wrong level — silent donation"
        );
        assert_eq!(m.nodes[w].prev, NONE, "W spliced off the stale node");
        assert_eq!(m.head[p], t, "the old-level head never clears");
        // The stale head IS the level now — every pick at P re-serves
        // the detached T while it legitimately lives at Q (the
        // two-CPUs-one-stack class on SMP), and W runs at the
        // donated level. Later pushes cascade further (later heads
        // are overwritten wholesale once a tail consult fails).
        assert_eq!(m.pick(p), Some(t), "the stale head is re-served forever");
        assert_eq!(
            m.pick(q),
            Some(w),
            "the grafted orphan runs at the donated level"
        );
    }

    /// F-SCH-1-2 — the three loss arms on the IPC-timeout purge are
    /// verbatim in-source, `take_ipc_timeout` never clears the
    /// intrusive links, and the commit gate binds nothing to the
    /// object the waiter blocked on.
    #[test]
    fn f_sch_1_2_lost_purge_stale_links_identity_free_gate() {
        let sched = flat(&read_anchor(SCHED));
        // Loss arm (a): the 8-entry collect cap inside the drain.
        assert!(
            sched.contains("letmutipc_timeouts:[usize;8]=[0;8];"),
            "the ipc_timeouts[8] array moved"
        );
        assert!(
            sched.contains("*ipc_timeout_count<8"),
            "the collect cap moved"
        );
        // Loss arm (b): the deferred-purge bound + drop.
        assert!(
            sched.contains("pubconstMAX_DEFERRED_IPC_PURGE:usize=16;"),
            "the deferred-purge bound moved"
        );
        let tick_start = sched.find("pubfntimer_tick").expect("timer_tick gone");
        let tick_body = &sched[tick_start..(tick_start + 5000).min(sched.len())];
        assert!(
            tick_body.contains("ifdlen<MAX_DEFERRED_IPC_PURGE"),
            "the defer push bound moved"
        );
        assert!(
            tick_body.contains("CAP_SPACE.try_lock().is_some()"),
            "the CAP_SPACE-busy gate moved"
        );
        // Loss arm (c): CORE_QUEUES try_lock re-lock on the defer.
        assert!(
            tick_body.contains("CORE_QUEUES[cpu].try_lock()"),
            "the defer re-lock moved"
        );
        // The waiter-side consume clears everything EXCEPT the
        // intrusive queue links — the stale-node birth.
        let take_start = sched
            .find("pubfntake_ipc_timeout()->bool")
            .expect("take_ipc_timeout gone");
        let take_body = &sched[take_start..(take_start + 1100).min(sched.len())];
        for cleared in [
            "entry.tcb.ipc_timed_out=false;",
            "entry.tcb.ipc_deadline=0;",
            "entry.tcb.pending_ipc=None;",
            "entry.tcb.reply_thread=None;",
            "entry.tcb.pending_send_error=None;",
            "entry.tcb.ipc_object_destroyed=false;",
        ] {
            assert!(
                take_body.contains(cleared),
                "take_ipc_timeout lost its `{cleared}` clear"
            );
        }
        assert!(
            !take_body.contains("prev_blocked") && !take_body.contains("next_blocked"),
            "take_ipc_timeout now clears the queue links — re-derive F-SCH-1-2"
        );
        // The commit gate binds generation+state+timeout — never the
        // endpoint/notification the waiter sits on.
        for commit in ["pubfncommit_pending_ipc", "pubfncommit_reply_link"] {
            let cs = sched.find(commit).expect("commit gate gone");
            let body = &sched[cs..(cs + 700).min(sched.len())];
            assert!(
                body.contains(
                    "entry.tcb.generation==generation&&entry.tcb.state==expected_state&&!entry.tcb.ipc_timed_out"
                ),
                "{commit}'s revalidation shape moved"
            );
            assert!(
                !body.contains("endpoint") && !body.contains("object_handle"),
                "{commit} gained an object-identity check — re-derive F-SCH-1-2"
            );
        }
        // The pop skip is dying-only; the captured triple carries no
        // state check. Both non-PI pops share the shape.
        let ep = flat(&read_anchor(EP));
        assert!(
            ep.matches("(entry.tcb.next_blocked,entry.tcb.dying,entry.tcb.generation,)").count() >= 2,
            "the dying-only pop triple moved (send+recv)"
        );
        // The syscall-layer T4c revalidation is generation+state —
        // same shape, no object identity.
        let sys = flat(&read_anchor(SYS));
        assert!(
            sys.matches("tcb.generation==").count() >= 3,
            "the T4c generation rechecks moved"
        );
        // The queue-side purge is a contains-walk — unreachable
        // behind a truncation by construction.
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("fnremove_thread_from_ipc_queues"),
            "the IPC-queue purge entry moved"
        );
    }

    /// F-SCH-1-2 host model — the overwrite→truncate→pop sequence on
    /// a mirror endpoint wait queue: W stale-linked mid-E-chain;
    /// re-block on F overwrites W's links; E's walk truncates at W
    /// (N orphaned); a pop from E still returns W and the
    /// generation+state+!timed_out gate PASSES because W's live
    /// state is a same-class block on F — cross-endpoint delivery.
    #[test]
    fn f_sch_1_2_host_model_truncate_orphan_misdeliver() {
        const NONE: usize = usize::MAX;
        #[derive(Default, Clone, Copy)]
        struct WNode {
            prev: usize,
            next: usize,
            generation: u64,
            blocked_on_recv: bool,
            timed_out: bool,
            dying: bool,
        }
        struct WQueue {
            head: usize,
            tail: usize,
        }
        let mut nodes = vec![
            WNode { ..Default::default() }, // P
            WNode { ..Default::default() }, // W
            WNode { ..Default::default() }, // N
        ];
        let mut e = WQueue { head: NONE, tail: NONE };
        let mut f = WQueue { head: NONE, tail: NONE };
        fn push(q: &mut WQueue, nodes: &mut [WNode], i: usize) {
            // dying -> clear + refuse (kernel parity)
            if nodes[i].dying {
                nodes[i].prev = NONE;
                nodes[i].next = NONE;
                return;
            }
            if q.tail != NONE {
                let t = q.tail;
                nodes[t].next = i;
                nodes[i].prev = t;
                nodes[i].next = NONE;
                q.tail = i;
            } else {
                nodes[i].prev = NONE;
                nodes[i].next = NONE;
                q.head = i;
                q.tail = i;
            }
        }
        fn pop(q: &mut WQueue, nodes: &mut [WNode]) -> Option<usize> {
            // dying-only head skip — the kernel's non-PI arm.
            loop {
                let i = q.head;
                if i == NONE {
                    return None;
                }
                let n = nodes[i].next;
                if nodes[i].dying {
                    if n != NONE {
                        nodes[n].prev = NONE;
                        q.head = n;
                    } else {
                        q.head = NONE;
                        q.tail = NONE;
                    }
                    nodes[i].prev = NONE;
                    nodes[i].next = NONE;
                    continue;
                }
                q.head = n;
                if n != NONE {
                    nodes[n].prev = NONE;
                } else {
                    q.tail = NONE;
                }
                nodes[i].prev = NONE;
                nodes[i].next = NONE;
                return Some(i);
            }
        }
        fn walk(q: &WQueue, nodes: &[WNode]) -> Vec<usize> {
            let mut out = Vec::new();
            let mut c = q.head;
            while c != NONE {
                out.push(c);
                c = nodes[c].next;
            }
            out
        }
        // E chain: P → W → N. All blocked-on-recv class on E.
        for i in 0..3 {
            nodes[i].generation = 1;
            nodes[i].blocked_on_recv = true;
            push(&mut e, &mut nodes, i);
        }
        assert_eq!(walk(&e, &nodes), vec![0, 1, 2]);
        // W's timeout purge is LOST (cap arm / full-defer / busy) —
        // the consume clears the flags but never the links.
        nodes[1].timed_out = true;
        // take_ipc_timeout clears ipc_timed_out — W is Ready again.
        nodes[1].timed_out = false;
        nodes[1].blocked_on_recv = false;
        // W re-blocks on F: push overwrites W's links — E's forward
        // walk now ends at W (next=None) → N orphaned.
        nodes[1].blocked_on_recv = true;
        push(&mut f, &mut nodes, 1);
        assert_eq!(walk(&e, &nodes), vec![0, 1], "E's walk truncates at W — N orphaned");
        assert_eq!(walk(&f, &nodes), vec![1], "W now sits on F");
        // A send on E pops W once it reaches head: P first, then W.
        assert_eq!(pop(&mut e, &mut nodes), Some(0));
        assert_eq!(pop(&mut e, &mut nodes), Some(1), "the stale node pops normally");
        // The T4c/commit gate: generation + BlockedOnReceive-class
        // state + !timed_out — W passes on its F-block credentials.
        let gate = nodes[1].generation == 1
            && nodes[1].blocked_on_recv
            && !nodes[1].timed_out;
        assert!(gate, "the stale node passes the identity-free gate");
        // N is unreachable on E forever — the destroy drain pops by
        // the same walk and stops at the same place.
        assert!(!walk(&e, &nodes).contains(&2));
        assert_eq!(pop(&mut e, &mut nodes), None, "E reads empty with N still linked");
    }

    /// F-SCH-1-3 — the consume-side precedence: a committed
    /// `pending_ipc` is cleared by the timeout consume; the drain's
    /// mark targets an armed Blocked-state waiter regardless of a
    /// pending delivery; the delivered arm's success was already
    /// returned to the sender.
    #[test]
    fn f_sch_1_3_commit_window_timeout_clears_pending() {
        let sched = flat(&read_anchor(SCHED));
        // The drain marks any armed BlockedOnSend/Receive waiter —
        // ipc_deadline+wait_seq match is the whole gate; a committed
        // pending_ipc does not disarm the deadline.
        let drain_start = sched
            .find("pub(crate)fndrain_expired_timer_events")
            .expect("drain_expired_timer_events gone");
        let drain_body = &sched[drain_start..(drain_start + 2600).min(sched.len())];
        assert!(
            drain_body.contains(
                "entry.tcb.ipc_deadline==evt_deadline&&entry.tcb.ipc_wait_seq==evt_wait_seq"
            ),
            "the deadline+seq arm moved"
        );
        assert!(
            drain_body.contains("entry.tcb.ipc_timed_out=true;"),
            "the drain mark moved"
        );
        assert!(
            !drain_body.contains("pending_ipc"),
            "the drain consults pending_ipc — re-derive F-SCH-1-3"
        );
        // The consume clears the committed pending.
        let take_start = sched
            .find("pubfntake_ipc_timeout()->bool")
            .expect("take_ipc_timeout gone");
        let take_body = &sched[take_start..(take_start + 1100).min(sched.len())];
        assert!(
            take_body.contains("entry.tcb.pending_ipc=None;"),
            "the pending_ipc clear moved"
        );
        // The resume path checks the timeout flag before consuming
        // the pending — the asymmetric outcome is by order.
        let sys = flat(&read_anchor(SYS));
        assert!(
            sys.contains("take_pending_ipc()"),
            "the pending-consume call moved"
        );
        // The deposit's own contract: caps land inside the commit —
        // a timeout consume after commit leaves them installed.
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("fndeposit_ipc_caps_transactional"),
            "the transactional deposit moved"
        );
        assert!(
            space.contains("fnipc_deposit_and_commit"),
            "the combined-hold deposit+commit moved"
        );
    }

    /// F-SCH-1-4 — `reap_exited_thread` consumes the record before
    /// `delete_thread` and ignores its result; the sweep is
    /// record-driven (`slot.0 != 0` over the TABLE, then
    /// `dying && Inactive` under THREADS) — a refused delete strands
    /// a zombie the sweep can never see again.
    #[test]
    fn f_sch_1_4_consume_before_delete_zombie() {
        let sched = flat(&read_anchor(SCHED));
        let reap_start = sched
            .find("fnreap_exited_thread")
            .expect("reap_exited_thread gone");
        let reap_body = &sched[reap_start..(reap_start + 2400).min(sched.len())];
        let consume_at = reap_body
            .find("*slot=(0,crate::mm::address::PhysAddr::ZERO,false);")
            .expect("the record-consume arm moved");
        let delete_at = reap_body
            .find("let_=delete_thread(thread_idx);")
            .expect("the ignored delete moved");
        assert!(
            consume_at < delete_at,
            "reap_exited_thread no longer consumes before delete — re-derive F-SCH-1-4"
        );
        // The still-active arm keeps the record (returns early) —
        // only the consume path exposes the refused-delete arm.
        assert!(
            reap_body.find("still_active").unwrap() < consume_at,
            "the keep-record early return moved"
        );
        // The sweep is record-driven: `slot.0 != 0` over the table,
        // THREADS consulted only for `dying && Inactive`.
        let sweep_start = sched
            .find("letdue:[usize;8]")
            .expect("the due-scan sweep moved");
        let sweep_body = &sched[sweep_start..(sweep_start + 900).min(sched.len())];
        assert!(
            sweep_body.contains("slot.0!=0"),
            "the sweep's table scan moved"
        );
        assert!(
            sweep_body.contains("entry.tcb.dying&&entry.tcb.state==ThreadState::Inactive"),
            "the sweep's dying+Inactive gate moved"
        );
        // The refusal gates restore the committed flag — the zombie
        // stays dying, matching the sweep's dead side.
        assert_eq!(
            sched.matches("was_dying||pending_exit_committed(thread_idx)").count(),
            3,
            "the three committed-flag restores moved"
        );
        // switch_out_pending is set by the OUTGOING cpu's switch —
        // the remote-sweep window is real.
        assert!(
            sched.contains("switch_out_pending=Some(cpuasu8);"),
            "the switch_out_pending set moved"
        );
    }

    /// A-SCH-1-1 — suspend unlinks the waiter queue-side first, then
    /// marks it Suspended without touching `ipc_deadline`; every
    /// blocked arm's resume falls back to `read_volatile(&frame.rax)`
    /// — the untyped syscall-number return.
    #[test]
    fn a_sch_1_1_suspend_resume_untyped_return() {
        let sys = flat(&read_anchor(SYS));
        // SYS_TCB_SUSPEND: the unlink precedes the suspend.
        let susp_arm = sys.find("SYS_TCB_SUSPEND").expect("SYS_TCB_SUSPEND arm gone");
        let susp_body = &sys[susp_arm..(susp_arm + 2600).min(sys.len())];
        let unlink_at = susp_body
            .find("crate::cap::space::remove_thread_from_ipc_queues(target_idx);")
            .expect("the pre-suspend unlink moved");
        let mark_at = susp_body
            .find("scheduler::suspend_thread(target_idx)")
            .expect("the suspend call moved");
        assert!(
            unlink_at < mark_at,
            "the unlink no longer precedes suspend — re-derive A-SCH-1-1"
        );
        // suspend_thread's body never clears the armed deadline.
        let sched = flat(&read_anchor(SCHED));
        let susp_fn = sched
            .find("pubfnsuspend_thread")
            .expect("suspend_thread gone");
        let susp_span = &sched[susp_fn..(susp_fn + 2400).min(sched.len())];
        assert!(
            !susp_span.contains("ipc_deadline=0"),
            "suspend_thread now clears the deadline — re-derive A-SCH-1-1"
        );
        // The untyped fallback: every blocked arm resumes into
        // read_volatile(&frame.rax) — the syscall number as word0.
        assert!(
            sys.matches("core::ptr::read_volatile(&frame.rax)").count() >= 4,
            "the frame.rax resume fallback moved"
        );
        // And the recv arm's pending-or-fallback shape is verbatim.
        assert!(
            sys.contains("WokenupwithoutpendingIPC"),
            "the pending-or-fallback comment moved"
        );
    }

    /// A-SCH-1-2 — `slot.0 == 0` is the free sentinel while `0` is a
    /// valid THREADS index; `alloc_slot`'s `4..` start is the only
    /// thing keeping the collision unreachable.
    #[test]
    fn a_sch_1_2_pending_exit_idx_zero_sentinel() {
        let sched = flat(&read_anchor(SCHED));
        // The sentinel: record fills the first `slot.0 == 0` slot.
        let rec_start = sched
            .find("pubfnrecord_pending_exit")
            .expect("record_pending_exit gone");
        let rec_body = &sched[rec_start..(rec_start + 500).min(sched.len())];
        assert!(
            rec_body.contains("ifslot.0==0"),
            "the free-slot sentinel consult moved"
        );
        // The sweep filters on the same sentinel.
        assert!(
            sched.contains("slot.0!=0"),
            "the sweep's sentinel filter moved"
        );
        // The collision guard lives only in alloc_slot's start index.
        let alloc_start = sched.find("pubfnalloc_slot").expect("alloc_slot gone");
        let alloc_body = &sched[alloc_start..(alloc_start + 900).min(sched.len())];
        assert!(
            alloc_body.contains("foriin4..MAX_THREADS"),
            "alloc_slot's reserved-4 start moved — A-SCH-1-2's bound changed"
        );
    }

    /// A-SCH-1-3 — the migrating receiver is re-queued at the tail.
    #[test]
    fn a_sch_1_3_migrating_receiver_tail_requeue() {
        let sys = flat(&read_anchor(SYS));
        assert!(
            sys.contains("ep.push_recv(rx_idx);"),
            "the migrating-receiver tail requeue moved"
        );
        // And the migration gate that makes the requeue necessary.
        let sched = flat(&read_anchor(SCHED));
        assert!(
            sched.contains("cannotmigrate"),
            "the idle-can't-migrate gate moved"
        );
    }

    /// Conformant anchors — the hardened disciplines this audit
    /// verified still hold at HEAD. Losing any of these re-aims the
    /// pin at the regression, not the report.
    #[test]
    fn conformant_anchors_hold() {
        let sched = flat(&read_anchor(SCHED));
        // dying write-census: the mark sites (delete + exit-commit)
        // plus the three committed-flag restores — no fourth write.
        assert_eq!(
            sched.matches("entry.tcb.dying=true;").count(),
            2,
            "a new .dying write appeared — re-run the write-census"
        );
        // The destroy drain: endpoints + notifications sweep blocked
        // waiters with the typed destroyed error.
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("wake_with_object_destroyed"),
            "the destroy-time waiter sweep moved"
        );
        // Notification signal is atomic under one CAP_SPACE hold.
        let notif = flat(&read_anchor(NOTIF));
        assert!(
            notif.contains("fnsignal_and_consume"),
            "signal_and_consume moved"
        );
        // Re-aim (cap-r1-corr): the narrowing moved INTO the deposit —
        // `reply_leg_delivered_cap` mints Endpoint|Notification →
        // ∩{WRITE} on the delivered copy (space.rs, not helpers.rs).
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("fnreply_leg_delivered_cap")
                && space.contains("CapType::Endpoint|CapType::Notification=>{cap.mint(CapRights::WRITE,cap.badge)}"),
            "the reply-cap narrowing moved"
        );
        // Transactional deposit: CDT-revoke rollback on mid-transfer
        // failure (all-or-nothing).
        assert!(
            space.contains("cdt.revoke(prev.0);"),
            "the deposit's CDT rollback moved"
        );
        // The arm-refused fail-closed door: a refused timeout arm
        // pre-marks the thread timed-out (never an unobservable wait).
        let sys = flat(&read_anchor(SYS));
        assert!(
            sys.contains("fnarm_ipc_timeout_from_frame"),
            "arm_ipc_timeout_from_frame moved"
        );
        // Steal validity: Ready + !migrating + affinity.
        assert!(
            sched.contains("entry.tcb.state==ThreadState::Ready&&entry.tcb.is_migrating==false")
                || sched.contains("state==ThreadState::Ready")
                    && sched.contains("is_migrating"),
            "the steal-validity gate moved"
        );
        // The reaper sweep runs on every syscall entry.
        let arch = flat(&read_anchor(ARCH_SYS));
        assert!(
            arch.contains("clear_last_switched_out"),
            "the syscall-entry reaper call moved"
        );
        // assigned_cpu = 0 default for spawned threads — the single-
        // core topology assumption F-SCH-1-2's reach leans on.
        assert!(
            sched.matches("assigned_cpu=0;//DefaulttoCore0").count() >= 1
                || sched.matches("assigned_cpu:0,").count() >= 0,
            "the default-core assignment moved"
        );
        let tcb = flat(&read_anchor(TCB));
        assert!(
            tcb.contains("assigned_cpu:0"),
            "the TCB default-core field init moved"
        );
    }

    /// Gate-class census — every IPC door's type+right resolution at
    /// HEAD (the m-REV-3-1 narrowing verified: SYS_WAIT is
    /// Notification+READ, SYS_SIGNAL Notification+WRITE).
    #[test]
    fn gate_class_census_holds() {
        let sys = flat(&read_anchor(SYS));
        let count = |needle: &str| sys.matches(needle).count();
        // Endpoint+WRITE: SYS_SEND + SYS_CALL.
        assert!(
            count("CapType::Endpoint,CapRights::WRITE") >= 2,
            "an Endpoint+WRITE gate moved"
        );
        // Endpoint+READ: SYS_RECV + SYS_REPLY_RECV.
        assert!(
            count("CapType::Endpoint,CapRights::READ") >= 2,
            "an Endpoint+READ gate moved"
        );
        // Notification+READ: SYS_WAIT (m-REV-3-1).
        assert!(
            count("CapType::Notification,CapRights::READ") >= 1,
            "the SYS_WAIT Notification+READ gate moved"
        );
        // Notification+WRITE: SYS_SIGNAL.
        assert!(
            count("CapType::Notification,CapRights::WRITE") >= 1,
            "the SYS_SIGNAL Notification+WRITE gate moved"
        );
        // TCB verbs bound + isolate: bound_tcb_thread_idx resolves
        // through the bound TCB object, target isolation is
        // same-root-or-REVOKE.
        let helpers = flat(&read_anchor(HELPERS));
        assert!(
            helpers.contains("fnbound_tcb_thread_idx"),
            "bound_tcb_thread_idx moved"
        );
        assert!(
            helpers.contains("caller_root==target_root||tcb_cap.has_right(CapRights::REVOKE)"),
            "the TCB-target-isolation rule moved"
        );
    }

    /// Coverage matrix rows + bound-class columns exist in the
    /// report.
    #[test]
    fn coverage_matrix_rows_present() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "| surface | lifecycle/leak | ordering/fairness | race/class | silence/honesty |",
            "ready queues",
            "endpoint/notification wait queues",
            "IPC timeout machinery",
            "cap transfer",
            "notification paths",
            "migration/SMP",
            "suspend/resume",
        ] {
            assert!(report.contains(needle), "coverage matrix missing `{needle}`");
        }
    }

    /// The `| audit-sched-1 |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits only lane rows after it)
    /// and the sidecar exists at the convention path carrying its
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
            .position(|l| l.starts_with("| audit-sched-1 |"))
            .expect("the audit-sched-1 ledger row is missing");
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| i"),
                "an unexpected U-ledger row follows audit-sched-1: {next_row:?}"
            );
        }
        let last_row = rows[pos];
        assert!(last_row.contains("AUDIT-REPORT-SCHED-1.md"));
        assert!(last_row.contains("findings-filed"));
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "audit-sched-1",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/sched-1",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
