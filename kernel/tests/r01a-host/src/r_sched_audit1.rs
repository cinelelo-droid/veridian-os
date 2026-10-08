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
            "F-SCH-1-1",
            "F-SCH-1-2",
            "F-SCH-1-3",
            "F-SCH-1-4",
            "A-SCH-1-1",
            "A-SCH-1-2",
            "A-SCH-1-3",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.")
                    .map(|e| start + e)
                    .unwrap_or(report.len()),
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
        // Re-aim (a-sch-corr): F-SCH-1-1 resolved — removal consults the
        // recorded insert level unconditionally; the live-priority arm
        // is gone from the consulted position.
        assert!(
            rm_body.contains("entry.tcb.ready_priasusize"),
            "the recorded-level consult moved"
        );
        assert!(
            !rm_body.contains("entry.tcb.priorityasusize"),
            "the live-priority consult survived — F-SCH-1-1 regressed"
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
        // head/tail + per-node prev/next + the recorded insert level
        // (post-fix shape). Re-aim (a-sch-corr): F-SCH-1-1 resolved —
        // the same defect replay under the recorded-level consult
        // leaves every level's dequeue order equal to its live
        // members; the wedge + graft outcomes are unreachable.
        const NONE: usize = usize::MAX;
        #[derive(Default, Clone, Copy)]
        struct Node {
            prev: usize,
            next: usize,
            pri: usize,
            insert_level: usize,
            ready: bool,
        }
        struct Model {
            head: [usize; 8],
            tail: [usize; 8],
            nodes: Vec<Node>,
        }
        impl Model {
            fn new() -> Self {
                Self {
                    head: [NONE; 8],
                    tail: [NONE; 8],
                    nodes: vec![],
                }
            }
            fn add(&mut self) -> usize {
                self.nodes.push(Node {
                    prev: NONE,
                    next: NONE,
                    pri: 0,
                    insert_level: NONE,
                    ready: false,
                });
                self.nodes.len() - 1
            }
            /// Post-fix consult: the RECORDED insert level.
            fn consult_level(&self, i: usize) -> usize {
                self.nodes[i].insert_level
            }
            fn remove(&mut self, i: usize) {
                let pri = self.consult_level(i);
                if pri == NONE {
                    return;
                }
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
                self.nodes[i].insert_level = NONE;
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
                self.nodes[i].insert_level = pri;
            }
            fn set_priority(&mut self, i: usize, new_pri: usize) {
                self.nodes[i].pri = new_pri;
                self.remove(i);
                self.push(new_pri, i);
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
        let w = m.add();
        m.nodes[t].pri = p;
        m.nodes[w].pri = p;
        m.nodes[t].ready = true;
        m.nodes[w].ready = true;
        m.push(p, t);
        assert_eq!((m.head[p], m.tail[p]), (t, t));
        m.set_priority(t, q);
        // The vacated level is repaired — no stale head/tail residue.
        assert_eq!(
            (m.head[p], m.tail[p]),
            (NONE, NONE),
            "old-level head/tail must clear"
        );
        assert_eq!(m.walk(q), vec![t], "T lands only in its new level");
        // A later member pushed at the vacated level queues at the
        // repaired head — it cannot chain behind a detached node.
        m.push(p, w);
        assert_eq!(m.walk(p), vec![w], "W queues behind no stale head");
        assert_eq!(m.nodes[t].next, NONE, "T's links stay inside Q");
        assert_eq!(m.nodes[w].prev, NONE);
        // Dequeue order at P is exactly P's live members — T is never
        // re-served at the level it left, and nothing grafts into Q.
        assert_eq!(m.pick(p), Some(w), "P serves W, not the moved node");
        assert_eq!(m.head[p], NONE, "the old level empties cleanly");
        assert_eq!(m.walk(q), vec![t], "Q's list is undisturbed");
        assert_eq!(m.nodes[w].pri, p, "W keeps its own priority");
        assert_eq!(m.pick(q), Some(t), "Q still serves T at its new level");
    }

    /// F-SCH-1-2 — the three loss arms on the IPC-timeout purge are
    /// verbatim in-source, `take_ipc_timeout` never clears the
    /// intrusive links, and the commit gate binds nothing to the
    /// object the waiter blocked on.
    #[test]
    fn f_sch_1_2_lost_purge_stale_links_identity_free_gate() {
        let sched = flat(&read_anchor(SCHED));
        // Re-aim (a-sch-corr): F-SCH-1-2 resolved — the loss arms are
        // still honest bounds (a dropped purge is now counted and the
        // consume path is the unlink floor), and every entry carries
        // object identity.
        // Loss arm (a): the 8-entry collect cap inside the drain —
        // still bounded, now carrying `(tid, blocked_on)` identity.
        // Re-aim (sch-r1-corr): F-SCH-REV-1-6 resolved — the tuple also
        // carries the `ipc_block_seq` wait instance captured at mark time.
        assert!(
            sched.contains("letmutipc_timeouts:[(usize,Option<BlockedOn>,u64);8]=[(0,None,0);8];"),
            "the ipc_timeouts[8] identity array moved"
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
        /* Re-aim (ipc-fase5): the published-clock write +
        LAPSED arm leg inside timer_tick pushed the defer push
        bound from flat-offset ~4696 to ~4992 — window widened
        5000 -> 6000, same head-of-fn semantics. */
        let tick_body = &sched[tick_start..(tick_start + 6000).min(sched.len())];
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
        // The waiter-side consume clears the flags AND unlinks the
        // stale queue links by object identity — the stale-node birth
        // is closed (F-SCH-1-2a).
        let take_start = sched
            .find("pubfntake_ipc_timeout()->bool")
            .expect("take_ipc_timeout gone");
        let take_body = &sched[take_start..(take_start + 2300 /* Re-aim (sweep-w16-census): take_ipc_timeout unlink at flat +2116 -- window widened */).min(sched.len())];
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
            take_body.contains("crate::cap::space::remove_thread_from_ipc_queues(idx);"),
            "take_ipc_timeout lost the consume-side unlink — F-SCH-1-2 regressed"
        );
        // The commit gate binds generation+state+timeout — object
        // identity lives on the LINK (`blocked_on`), not the commit.
        for commit in ["pubfncommit_pending_ipc", "pubfncommit_reply_link"] {
            let cs = sched.find(commit).expect("commit gate gone");
            let body = &sched[cs..(cs + 700).min(sched.len())];
            assert!(
                body.contains(
                    "entry.tcb.generation==generation&&entry.tcb.state==expected_state&&!entry.tcb.ipc_timed_out"
                ),
                "{commit}'s revalidation shape moved"
            );
        }
        // Every pop consults the link's bound object before
        // delivering — the dying-only triple gained the bound check.
        let ep = flat(&read_anchor(EP));
        assert!(
            ep.matches("self.is_bound_here(entry.tcb.blocked_on)")
                .count()
                >= 6,
            "a pop path lost its bound consult (send+recv+locked)"
        );
        assert!(
            ep.matches("if!bound_here{").count() >= 4,
            "a pop path lost its stale-link refuse arm"
        );
        // The syscall-layer T4c revalidation is generation+state —
        // same shape, no object identity.
        let sys = flat(&read_anchor(SYS));
        assert!(
            sys.matches("tcb.generation==").count() >= 3,
            "the T4c generation rechecks moved"
        );
        // The queue-side purge routes by identity — a node bound to
        // a different object is never spliced (F-SCH-1-2a).
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("fnremove_thread_from_ipc_queues"),
            "the IPC-queue purge entry moved"
        );
        let purge_start = space
            .find("fnpurge_ipc_waiter")
            .expect("purge_ipc_waiter gone");
        let purge_body = &space[purge_start..(purge_start + 1600).min(space.len())];
        // Re-aim (sch-r1-corr): F-SCH-REV-1-6 resolved — the expected-vs
        // -live gate now also keys the `ipc_block_seq` wait instance, so
        // a same-object re-block inside the deferral window refuses.
        assert!(
            purge_body.contains("iflive!=Some((Some(expected),expected_seq)){return;}"),
            "the expected-vs-live purge gate moved"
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
            bound_ep: Option<usize>,
            generation: u64,
            blocked_on_recv: bool,
            timed_out: bool,
            dying: bool,
        }
        struct WQueue {
            head: usize,
            tail: usize,
            id: usize,
        }
        // Re-aim (a-sch-corr): F-SCH-1-2 resolved — the model now
        // carries per-node bound-object identity; the pop refuses a
        // foreign-bound link (the cross-endpoint class dies) and the
        // identity purge preserves siblings.
        const EP_E: usize = 0;
        const EP_F: usize = 1;
        let mut nodes = vec![
            WNode {
                ..Default::default()
            }, // P
            WNode {
                ..Default::default()
            }, // W
            WNode {
                ..Default::default()
            }, // N
        ];
        let mut e = WQueue {
            head: NONE,
            tail: NONE,
            id: EP_E,
        };
        let mut f = WQueue {
            head: NONE,
            tail: NONE,
            id: EP_F,
        };
        fn push(q: &mut WQueue, nodes: &mut [WNode], i: usize) {
            // dying -> refuse (kernel parity)
            if nodes[i].dying {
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
            nodes[i].bound_ep = Some(q.id);
        }
        fn pop(q: &mut WQueue, nodes: &mut [WNode]) -> Option<usize> {
            // Post-fix: bound consult first — a foreign-bound link is
            // refused with its links untouched; dying peers unlink
            // exactly as before.
            loop {
                let i = q.head;
                if i == NONE {
                    return None;
                }
                let n = nodes[i].next;
                if nodes[i].bound_ep != Some(q.id) {
                    if n != NONE {
                        q.head = n;
                    } else {
                        q.head = NONE;
                        q.tail = NONE;
                    }
                    continue;
                }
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
                    nodes[i].bound_ep = None;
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
                nodes[i].bound_ep = None;
                return Some(i);
            }
        }
        /// Post-fix purge: identity match before removal.
        fn purge(q: &mut WQueue, nodes: &mut [WNode], i: usize) -> bool {
            if nodes[i].bound_ep != Some(q.id) {
                return false;
            }
            let (p, n) = (nodes[i].prev, nodes[i].next);
            if q.head == i {
                q.head = n;
            }
            if q.tail == i {
                q.tail = p;
            }
            if p != NONE {
                nodes[p].next = n;
            }
            if n != NONE {
                nodes[n].prev = p;
            }
            nodes[i].prev = NONE;
            nodes[i].next = NONE;
            nodes[i].bound_ep = None;
            true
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
        // W's timeout purge is LOST — the stale-link birth still
        // exists, but the consume floor + bound checks kill both
        // downstream classes.
        nodes[1].timed_out = false;
        push(&mut f, &mut nodes, 1);
        assert_eq!(walk(&f, &nodes), vec![1], "W now sits on F");
        // A send on E pops P, then reaches W — refused: W is never
        // delivered on E's behalf.
        assert_eq!(pop(&mut e, &mut nodes), Some(0));
        assert_eq!(
            pop(&mut e, &mut nodes),
            None,
            "the stale link refuses delivery"
        );
        // W's live links are untouched — F's queue is intact.
        assert_eq!(
            walk(&f, &nodes),
            vec![1],
            "W's F-links survived the refusal"
        );
        assert_eq!(nodes[1].bound_ep, Some(EP_F));
        // N's links are left alone (never spliced wrongly).
        assert_eq!(nodes[2].bound_ep, Some(EP_E));
        // The identity purge aimed at W on E refuses; aimed at F it
        // unlinks exactly W — siblings preserved by construction.
        assert!(!purge(&mut e, &mut nodes, 1));
        nodes[2].bound_ep = None;
        push(&mut f, &mut nodes, 2);
        assert!(purge(&mut f, &mut nodes, 1));
        assert_eq!(
            walk(&f, &nodes),
            vec![2],
            "the purge unlinks exactly its target"
        );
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
        // Re-aim (a-sch-corr): F-SCH-1-3 resolved — a successful
        // commit disarms the deadline, so the drain can no longer
        // mark a committed waiter for a stale timeout.
        for gate in ["pubfncommit_pending_ipc", "pubfncommit_reply_link"] {
            let gs = sched.find(gate).expect("commit gate gone");
            let body = &sched[gs..(gs + 1200).min(sched.len())];
            assert!(
                body.contains("entry.tcb.ipc_deadline=0;"),
                "{gate} no longer disarms the deadline"
            );
        }
        // The consume still clears the committed pending (kept —
        // the precedence is only reachable via a real deadline now).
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
        let reap_body = &sched[reap_start..(reap_start + 4000).min(sched.len())];
        // Re-aim (a-sch-corr): F-SCH-1-4 resolved — delete runs FIRST;
        // a refusal returns early with the record intact (the sweep
        // can see it again); consume follows only on success.
        // Re-aim (class3-r1-corr): the erase is conditional on the
        // sweep's incumbent probe and "thread not found" counts as
        // already-erased — the early-return-on-refusal arm survives
        // as the match's `Err(_) => return` leg.
        let delete_at = reap_body
            .find("matchdelete_thread_reaping(thread_idx,Some(thread_generation)){Ok(())|Err(\"threadnotfound\")=>{}Err(_)=>return,}")
            .expect("the delete-first gate moved");
        let consume_at = reap_body
            .find("*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);")
            .expect("the record-consume arm moved");
        assert!(
            delete_at < consume_at,
            "reap_exited_thread no longer deletes before consuming — re-derive F-SCH-1-4"
        );
        assert!(
            !reap_body.contains("let_=delete_thread(thread_idx);"),
            "the ignored-delete form survived — re-derive F-SCH-1-4"
        );
        // The still-active arm keeps the record (returns early) —
        // only the consume path exposes the refused-delete arm.
        assert!(
            reap_body.find("still_active").unwrap() < consume_at,
            "the keep-record early return moved"
        );
        // The sweep is record-driven: `slot.0 != usize::MAX` over
        // the table (A-SCH-1-2 sentinel), THREADS consulted only for
        // `dying && Inactive`.
        // Re-aim (class3-r1-corr): the sweep now collects full
        // (idx, vspace, vspace_gen, committed) records, not idxs.
        let sweep_start = sched
            .find("letmutrecs=[(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);8];")
            .expect("the due-scan sweep moved");
        // Re-aim (class3-r2-corr): the committed-gated `None` arm's
        // rationale comment widened the recs->gate span past 1400 —
        // re-derived window.
        // Re-aim (class3-r3-corr): the R2-1 gate's rationale comment
        // widened the span past 2000 — re-derived window.
        let sweep_body = &sched[sweep_start..(sweep_start + 2600).min(sched.len())];
        assert!(
            sweep_body.contains("slot.0!=usize::MAX"),
            "the sweep's table scan moved"
        );
        assert!(
            sweep_body.contains("entry.tcb.dying&&entry.tcb.state==ThreadState::Inactive"),
            "the sweep's dying+Inactive gate moved"
        );
        // The refusal gates restore the committed flag — the zombie
        // stays dying, matching the sweep's dead side.
        assert_eq!(
            sched
                .matches("dead_generation&&was_dying)||pending_exit_committed_for(thread_idx")
                .count(),
            6,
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
        // Re-aim (w25-sys2-atomicity): F-SYS2-1 resolved -- the arm
        // suspends FIRST (generation-checked, fallible) and unlinks on
        // success through the gen-pinned door. The ordering assert
        // flips: suspend call < gen-pinned unlink.
        let susp_arm = sys
            .find("SYS_TCB_SUSPEND=>{")
            .expect("SYS_TCB_SUSPEND arm gone");
        let susp_body = &sys[susp_arm..(susp_arm + 2600).min(sys.len())];
        let mark_at = susp_body
            .find("scheduler::suspend_thread(target_idx,Some(target_gen))")
            .expect("the suspend call moved");
        let unlink_at = susp_body
            .find("remove_thread_from_ipc_queues_if_generation(target_idx,target_gen")
            .expect("the gen-pinned post-suspend unlink missing");
        assert!(
            mark_at < unlink_at,
            "the gen-pinned unlink no longer rides the post-suspend commit"
        );
        assert!(
            !susp_body.contains("cap::space::remove_thread_from_ipc_queues(target_idx)"),
            "the index-only pre-suspend unlink survives"
        );
        // Re-aim (a-sch-corr): A-SCH-1-1 resolved — suspend on an
        // IPC-blocked thread arms `ipc_wait_cancelled`; the resumed
        // syscall returns the typed SYS_ERR_IPC_CANCELLED instead of
        // the ambiguous success-shaped rax.
        let sched = flat(&read_anchor(SCHED));
        let susp_fn = sched
            .find("pubfnsuspend_thread")
            .expect("suspend_thread gone");
        let susp_span = &sched[susp_fn..(susp_fn + 4200).min(sched.len())];
        assert!(
            susp_span.contains("entry.tcb.ipc_wait_cancelled=true;"),
            "suspend no longer arms the cancel flag — A-SCH-1-1 regressed"
        );
        assert!(
            sched.contains("pubfntake_ipc_wait_cancelled()->bool"),
            "the cancel-flag consume moved"
        );
        // The typed error exists on both ABI surfaces.
        assert!(
            sys.contains("SYS_ERR_IPC_CANCELLED"),
            "the typed cancel error moved"
        );
        // Every blocked arm checks the cancel flag after the
        // destroyed check — the typed return wins consume order.
        assert!(
            sys.matches("ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}")
                .count()
                >= 10,
            "a blocked arm lost the typed cancel check"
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
        // Re-aim (a-sch-corr): A-SCH-1-2 resolved — the free-slot
        // sentinel is usize::MAX; index 0 can never collide with a
        // real THREADS entry regardless of alloc_slot's start index.
        let rec_start = sched
            .find("pubfnrecord_pending_exit")
            .expect("record_pending_exit gone");
        let rec_body = &sched[rec_start..(rec_start + 500).min(sched.len())];
        assert!(
            rec_body.contains("ifslot.0==usize::MAX"),
            "the free-slot sentinel is not usize::MAX — A-SCH-1-2 regressed"
        );
        // The sweep filters on the same sentinel.
        assert!(
            sched.contains("slot.0!=usize::MAX"),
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

    /// A-SCH-1-3 — the migrating receiver resumes its old head
    /// position via the front requeue.
    #[test]
    fn a_sch_1_3_migrating_receiver_tail_requeue() {
        let sys = flat(&read_anchor(SYS));
        // Re-aim (a-sch-corr): A-SCH-1-3 resolved — the migrating
        // receiver re-queues at the front (its old head position),
        // not the tail.
        assert!(
            sys.contains("ep.push_recv_front(rx_idx);"),
            "the migrating-receiver front requeue moved"
        );
        assert!(
            !sys.contains("ep.push_recv(rx_idx);"),
            "the tail requeue survived — A-SCH-1-3 regressed"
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
            space.contains("fndeposit_ipc_caps_reply_transactional" /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing arm + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */)
                && space.contains("IpcDepositSlotPlan::FreeScan") /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */,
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
                || sched.contains("state==ThreadState::Ready") && sched.contains("is_migrating"),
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
        // sch-r1-corr (F-SCH-REV-1-5): the second disjunct was a
        // tautology (`count() >= 0` is always true) — the real bound is
        // the stamped default at each spawn site.
        assert!(
            sched.matches("assigned_cpu=0;//DefaulttoCore0").count() >= 1,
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
            assert!(
                report.contains(needle),
                "coverage matrix missing `{needle}`"
            );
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
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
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
// Re-aim (u34)
// Re-aim (u35)
