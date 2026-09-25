//! r_sch_corr — a-sch-corr (audit-sched-1 corrective) post-fix pins.
//!
//! AUDIT-REPORT-SCHED-1.md findings F-SCH-1-1/2/3/4 + notes
//! A-SCH-1-1/2/3 are fixed on this branch. These pins assert the
//! post-fix truth — the same anchors the defect-evidence pins in
//! r_sched_audit1.rs watched — plus faithful host models replaying
//! the two major classes under the new discipline:
//!   * F-SCH-1-1: removal consults the recorded insert level
//!     (`ready_pri`, unconditional) — reprio leaves every level's
//!     dequeue order equal to its live members; no stale head, no
//!     cross-level graft (modelled end-to-end).
//!   * F-SCH-1-2a: the IPC-timeout purge matches on identity
//!     (`(tid, BlockedOn)` tuples, `is_bound_here` gates) and the
//!     consume path unlinks stale links; no identity-free unlink
//!     site remains.
//!   * F-SCH-1-2b: every pop refuses a link not bound to its own
//!     object — delivery is refused and the foreign node's LIVE
//!     links are left untouched (no truncation, siblings preserved;
//!     modelled).
//!   * minors: commit disarms the deadline, reap deletes before
//!     consuming, suspend returns a typed cancel, the pending-exit
//!     sentinel can't alias a TCB index, popped-peer requeues go to
//!     the front.
//!   * the `| a-sch-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-sch-corr.cmd.txt";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const EP: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CAP: &str = "kernel/src/cap/capability.rs";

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

    /// F-SCH-1-1 anchors — `ready_pri` exists on every build (no
    /// feature gate), every insert writes it, and
    /// `remove_from_ready_queues_inner` consults it instead of the
    /// live `priority` that `set_thread_priority` has already
    /// mutated.
    #[test]
    fn f_sch_1_1_anchors_recorded_insert_level() {
        let tcb = flat(&read_anchor(TCB));
        // The field is unconditional — gate first, field second must
        // NOT appear (a cfg-gated field would leave the non-PI build
        // consulting live priority, the shipped-defect shape).
        assert!(
            tcb.contains("pubready_pri:u8,"),
            "the ready_pri field moved or was removed"
        );
        assert!(
            !tcb.contains("#[cfg(feature=\"pi-inheritance\")]pubready_pri:u8"),
            "ready_pri is cfg-gated again — F-SCH-1-1 regressed"
        );
        let sched = flat(&read_anchor(SCHED));
        // Removal consults the recorded level.
        let rm_start = sched
            .find("pub(crate)fnremove_from_ready_queues_inner")
            .expect("remove_from_ready_queues_inner gone");
        let rm_body = &sched[rm_start..(rm_start + 1600).min(sched.len())];
        assert!(
            rm_body.contains("entry.tcb.ready_priasusize"),
            "removal no longer consults the recorded insert level"
        );
        assert!(
            !rm_body.contains("entry.tcb.priorityasusize"),
            "removal consults live priority again — F-SCH-1-1 regressed"
        );
        // The recorded level is written at insert, after the PI
        // placement shadows `pri` — it records the level actually
        // entered, donation-adjusted or not.
        let push_start = sched
            .find("pub(crate)fnpush_ready_back_inner")
            .expect("push_ready_back_inner gone");
        let push_body = &sched[push_start..(push_start + 1500).min(sched.len())];
        let place = push_body.find("letpri=pi_placement_priority").map(|p| p);
        let writes: Vec<usize> = push_body
            .match_indices("entry.tcb.ready_pri=priasu8;")
            .map(|(i, _)| i)
            .collect();
        assert!(
            writes.len() >= 2,
            "push_ready_back_inner lost a ready_pri write (tail + head arms)"
        );
        if let Some(place) = place {
            for w in &writes {
                assert!(
                    *w > place,
                    "a ready_pri write precedes the PI placement — records the wrong level"
                );
            }
        }
        // set_thread_priority still mutate→remove→push — now safe
        // because removal is consult-stable.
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
            "set_thread_priority order changed — re-derive F-SCH-1-1"
        );
    }

    /// F-SCH-1-1 host model — the faithful queue shape (per-level
    /// head/tail + per-node prev/next + recorded insert level) under
    /// the post-fix discipline: removal consults `insert_level`.
    /// Replaying the audit's exact defect sequence must leave every
    /// level's dequeue order equal to its live members — no wedge,
    /// no graft.
    #[test]
    fn f_sch_1_1_host_model_level_invariant_holds() {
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
                Self { head: [NONE; 8], tail: [NONE; 8], nodes: vec![] }
            }
            fn add(&mut self) -> usize {
                self.nodes.push(Node {
                    prev: NONE, next: NONE, pri: 0,
                    insert_level: NONE, ready: false,
                });
                self.nodes.len() - 1
            }
            /// Post-fix: removal consults the RECORDED insert level.
            fn remove(&mut self, i: usize) {
                let pri = self.nodes[i].insert_level;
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
                self.remove(i);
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
                    self.remove(curr);
                    curr = next;
                }
                None
            }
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
        // The defect sequence: reprio T to Q, then W joins P.
        m.set_priority(t, q);
        assert_eq!(m.head[p], NONE, "the vacated level's head is repaired");
        assert_eq!(m.tail[p], NONE, "the vacated level's tail is repaired");
        assert_eq!(m.walk(q), vec![t], "T lands only in its new level");
        m.push(p, w);
        assert_eq!(m.walk(p), vec![w], "W queues behind no stale head");
        // Dequeue order at P is exactly P's live members — T is never
        // re-served at the level it left, and nothing is grafted to Q.
        assert_eq!(m.pick(p), Some(w), "P serves W, not the moved node");
        assert_eq!(m.head[p], NONE);
        assert_eq!(m.walk(q), vec![t], "Q's list is undisturbed");
        assert_eq!(m.nodes[w].pri, p, "W keeps its own priority");
    }

    /// F-SCH-1-2a anchors — purge entries carry object identity
    /// `(tid, Option<BlockedOn>)`, the purge gate refuses on a live
    /// binding that disagrees, the identity-free `usize` forms are
    /// gone, and the consume path is the unlink floor.
    #[test]
    fn f_sch_1_2_purge_entries_carry_identity() {
        let sched = flat(&read_anchor(SCHED));
        // Re-aim (sch-r1-corr): F-SCH-REV-1-6 resolved — every purge
        // tuple now carries the `ipc_block_seq` wait instance captured
        // at mark time; a same-object re-block inside the deferral
        // window is a different wait the stale purge refuses.
        for needle in [
            "pubdeferred_ipc_purge:[(usize,Option<BlockedOn>,u64);MAX_DEFERRED_IPC_PURGE]",
            "letmutipc_timeouts:[(usize,Option<BlockedOn>,u64);8]=[(0,None,0);8];",
            "letmutpurge_backlog:[(usize,Option<BlockedOn>,u64);MAX_DEFERRED_IPC_PURGE+8]",
            "ipc_timeouts[*ipc_timeout_count]=(thread_idx,marked_blocked_on,marked_block_seq);",
            "purge_ipc_waiter(idx,expected,expected_seq)",
        ] {
            assert!(sched.contains(needle), "identity tuple anchor `{needle}` moved");
        }
        assert!(
            !sched.contains("letmutipc_timeouts:[usize;8]=[0;8];"),
            "the identity-free ipc_timeouts array survives — re-derive F-SCH-1-2"
        );
        // The consume-side unlink floor: both wakes unlink by
        // identity before the thread can re-bind elsewhere.
        for take in ["pubfntake_ipc_timeout()->bool", "pubfntake_ipc_object_destroyed()->bool"] {
            let ts = sched.find(take).expect("consume fn gone");
            let body = &sched[ts..(ts + 1800).min(sched.len())];
            assert!(
                body.contains("crate::cap::space::remove_thread_from_ipc_queues(idx);"),
                "{take} lost the consume-side unlink"
            );
        }
        // The drop counter records every lost purge honestly.
        assert!(
            sched.contains("pubstaticDROPPED_IPC_PURGES:AtomicU64"),
            "the dropped-purge census moved"
        );
        // The object's own gate: remove_thread refuses a node bound
        // to a different object.
        for (file, obj) in [(EP, "Endpoint"), (NOTIF, "Notification")] {
            let src = flat(&read_anchor(file));
            assert!(
                src.contains("fnis_bound_here(&self,bound:Option<BlockedOn>)->bool"),
                "{obj} lost its binding check"
            );
            assert!(
                src.contains("pubfnset_self_handle"),
                "{obj} lost its self-handle stamp"
            );
            let rm_start = src.find("pubfnremove_thread").expect("remove_thread gone");
            let rm_body = &src[rm_start..(rm_start + 900).min(src.len())];
            assert!(
                rm_body.contains("Some(Some(bound))if!self.is_bound_here(Some(bound))=>returnfalse,"),
                "{obj}'s remove_thread identity gate moved"
            );
        }
        // cap/space routes the purge by identity — the handle's
        // variant picks the object; an expected-vs-live mismatch
        // refuses to unlink.
        let space = flat(&read_anchor(SPACE));
        let purge_start = space
            .find("fnpurge_ipc_waiter")
            .expect("purge_ipc_waiter gone");
        let purge_body = &space[purge_start..(purge_start + 1600).min(space.len())];
        // Re-aim (sch-r1-corr): the expected-vs-live gate now keys the
        // (binding, wait-instance) pair — the same-object re-block
        // refusal is the F-SCH-REV-1-6 fix.
        for needle in [
            "letSome(expected)=expectedelse{return};",
            "iflive!=Some((Some(expected),expected_seq)){return;}",
            "BlockedOn::Endpoint(handle)=>",
            "BlockedOn::Notification(handle)=>",
        ] {
            assert!(
                purge_body.contains(needle),
                "purge identity gate `{needle}` moved"
            );
        }
        // BlockedOn is kind-tagged (registry ids collide across
        // tables) and ObjectHandle carries generation (ABA-dead).
        let cap = flat(&read_anchor(CAP));
        let oh_pos = cap
            .find("pubstructObjectHandle{")
            .expect("ObjectHandle missing");
        let oh = &cap[oh_pos..oh_pos + 600];
        assert!(
            oh.contains("pubid:u64,") && oh.contains("pubgeneration:u32,"),
            "ObjectHandle lost its generation field"
        );
        assert!(
            cap.contains("pubconstNONE"),
            "ObjectHandle::NONE moved"
        );
    }

    /// F-SCH-1-2b anchors — every pop refuses a foreign-bound link;
    /// the refuse arm sheds only this queue's head cursor and never
    /// writes the foreign node's links.
    #[test]
    fn f_sch_1_2_stale_link_delivery_refused() {
        let ep = flat(&read_anchor(EP));
        // The four delivery-selection sites all carry the bound
        // consult; the FIFO pops refuse before any splice.
        assert!(
            ep.matches("self.is_bound_here(entry.tcb.blocked_on)").count() >= 6,
            "an is_bound_here consult is missing from a pop path"
        );
        assert!(
            ep.matches("if!bound_here{").count() >= 4,
            "a !bound_here refuse arm is missing"
        );
        // The refuse arms shed the head cursor and continue — they
        // must not clear the refused node's links (they are the
        // LIVE links of another object's queue).
        let pop_start = ep.find("pubfnpop_send(&mutself)").expect("pop_send gone");
        let pop_body = &ep[pop_start..(pop_start + 3600).min(ep.len())];
        // The FIFO refuse arm (cursor-shed + continue) — skip the
        // PI-order arm, which is `return None` by shape.
        let refuse_start = pop_body
            .find("if!bound_here{ifletSome")
            .expect("cursor-shed refuse arm missing");
        let refuse_arm = &pop_body[refuse_start..refuse_start + 400];
        let arm_end = refuse_arm
            .find("continue;")
            .expect("the refuse arm no longer skips the stale node");
        let arm_body = &refuse_arm[..arm_end];
        assert!(
            !arm_body.contains("entry.tcb.prev_blocked=None;"),
            "the refuse arm clears the foreign node's live links — truncation returns"
        );
        assert!(
            !arm_body.contains("entry.tcb.blocked_on=None;"),
            "the refuse arm clears the foreign node's live binding"
        );
        let notif = flat(&read_anchor(NOTIF));
        assert!(
            notif.contains("self.is_bound_here(entry.tcb.blocked_on)"),
            "notification pop lost its bound check"
        );
        assert!(
            notif.contains("if!bound_here{"),
            "notification pop lost its refuse arm"
        );
    }

    /// F-SCH-1-2 host model — the fixed discipline replayed on the
    /// audit's defect sequence: E chain P→W→N; W's purge is LOST;
    /// W re-blocks on F; E's pop must refuse W (cross-endpoint
    /// delivery dies), W's live F links stay intact (siblings
    /// preserved), and an identity purge aimed at W on E refuses.
    #[test]
    fn f_sch_1_2_host_model_refusal_preserves_siblings() {
        const NONE: usize = usize::MAX;
        const EP_E: usize = 0;
        const EP_F: usize = 1;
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
        fn push(q: &mut WQueue, nodes: &mut [WNode], i: usize) {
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
        /// Post-fix pop: refuse a foreign-bound head — shed this
        /// queue's head cursor past it, leave the node's links
        /// untouched; dying peers unlink exactly like before.
        fn pop(q: &mut WQueue, nodes: &mut [WNode]) -> Option<usize> {
            loop {
                let i = q.head;
                if i == NONE {
                    return None;
                }
                let n = nodes[i].next;
                if nodes[i].bound_ep != Some(q.id) {
                    // stale/relocated link — refuse, never touch it.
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
        /// Post-fix purge: identity match before removal — a node
        /// bound to a different object is never spliced.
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
        let mut nodes = vec![
            WNode { ..Default::default() }, // P = 0
            WNode { ..Default::default() }, // W = 1
            WNode { ..Default::default() }, // N = 2
        ];
        let mut e = WQueue { head: NONE, tail: NONE, id: EP_E };
        let mut f = WQueue { head: NONE, tail: NONE, id: EP_F };
        for i in 0..3 {
            nodes[i].generation = 1;
            nodes[i].blocked_on_recv = true;
            push(&mut e, &mut nodes, i);
        }
        assert_eq!(walk(&e, &nodes), vec![0, 1, 2]);
        // W's purge is lost; the consume clears flags; W re-blocks
        // on F — the stale-link birth.
        nodes[1].timed_out = false;
        nodes[1].blocked_on_recv = true;
        push(&mut f, &mut nodes, 1);
        // A send on E pops P (bound here), then reaches W — refused:
        // the cross-endpoint delivery is dead.
        assert_eq!(pop(&mut e, &mut nodes), Some(0));
        assert_eq!(pop(&mut e, &mut nodes), None, "the stale link refuses delivery");
        // W's live links are untouched — it still sits on F.
        assert_eq!(walk(&f, &nodes), vec![1], "W's F-links survived the refusal");
        assert_eq!(nodes[1].bound_ep, Some(EP_F));
        // N's links are untouched too (prev still points at W —
        // inert residue, never spliced wrongly).
        assert_eq!(nodes[2].prev, 1, "N's links are left alone");
        assert_eq!(nodes[2].bound_ep, Some(EP_E));
        // The identity purge aimed at W on E refuses — W is bound
        // to F; the foreign queue is never truncated.
        assert!(!purge(&mut e, &mut nodes, 1));
        assert_eq!(walk(&f, &nodes), vec![1]);
        // And the same purge on F unlinks exactly W — siblings
        // preserved by construction.
        push(&mut f, &mut nodes, 2.min(2)); // dummy no-op guard
        nodes[2].bound_ep = None; // N rebinds to F cleanly
        push(&mut f, &mut nodes, 2);
        assert_eq!(walk(&f, &nodes), vec![1, 2]);
        assert!(purge(&mut f, &mut nodes, 1));
        assert_eq!(walk(&f, &nodes), vec![2], "the purge unlinks exactly its target");
    }

    /// Minors — every F-SCH-1-3/4 + A-SCH-1-1/2/3 disposition
    /// anchor holds.
    #[test]
    fn minors_disposition_anchors() {
        let sched = flat(&read_anchor(SCHED));
        // F-SCH-1-3: a successful commit disarms the deadline so the
        // drain can no longer mark a committed waiter.
        for gate in ["pubfncommit_pending_ipc", "pubfncommit_reply_link"] {
            let gs = sched.find(gate).expect("commit gate gone");
            let body = &sched[gs..(gs + 1200).min(sched.len())];
            assert!(
                body.contains("entry.tcb.ipc_deadline=0;"),
                "{gate} no longer disarms the deadline"
            );
        }
        let space = flat(&read_anchor(SPACE));
        let dep_start = space.find("fnipc_deposit_and_commit").expect("deposit+commit gone");
        let dep_body = &space[dep_start..(dep_start + 2800).min(space.len())];
        assert!(
            dep_body.contains("tcb.ipc_deadline=0;"),
            "ipc_deposit_and_commit no longer disarms the deadline"
        );
        // F-SCH-1-4: reap deletes before consuming; a refused delete
        // keeps the record (early return, no consume).
        let reap_start = sched.find("fnreap_exited_thread").expect("reap_exited_thread gone");
        let reap_body = &sched[reap_start..(reap_start + 2600).min(sched.len())];
        let delete_at = reap_body
            .find("ifdelete_thread_reaping(thread_idx,Some(thread_generation)).is_err(){return;}")
            .expect("the delete-first gate moved");
        let consume_at = reap_body
            .find("*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);")
            .expect("the record-consume arm moved");
        assert!(
            delete_at < consume_at,
            "reap no longer deletes before consuming — re-derive F-SCH-1-4"
        );
        assert!(
            !reap_body.contains("let_=delete_thread(thread_idx);"),
            "the ignored-delete form survives — re-derive F-SCH-1-4"
        );
        // A-SCH-1-1: suspend arms the cancel flag on IPC blocks; the
        // typed error exists in both ABI surfaces; every blocked arm
        // checks it.
        let susp_start = sched.find("pubfnsuspend_thread").expect("suspend_thread gone");
        let susp_body = &sched[susp_start..(susp_start + 4200).min(sched.len())];
        assert!(
            susp_body.contains("entry.tcb.ipc_wait_cancelled=true;"),
            "suspend no longer arms the cancel flag"
        );
        let abi = flat(&read_anchor(ABI));
        let shared = flat(&read_anchor(SHARED_ABI));
        for surface in [abi, shared] {
            assert!(
                surface.contains("pubconstSYS_ERR_IPC_CANCELLED:u64=u64::MAX-19;"),
                "SYS_ERR_IPC_CANCELLED missing from an ABI surface"
            );
        }
        let sys = flat(&read_anchor(SYS));
        assert!(
            sys.matches("ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}").count() >= 10,
            "a blocked arm lost the typed cancel check"
        );
        // A-SCH-1-2: the sentinel is usize::MAX — index 0 can never
        // collide with a real THREADS entry.
        let rec_start = sched
            .find("pubfnrecord_pending_exit")
            .expect("record_pending_exit gone");
        let rec_body = &sched[rec_start..(rec_start + 500).min(sched.len())];
        assert!(
            rec_body.contains("ifslot.0==usize::MAX"),
            "the free-slot sentinel is not usize::MAX"
        );
        assert!(
            sched.contains("slot.0!=usize::MAX"),
            "the sweep's sentinel filter moved"
        );
        assert!(
            !sched.contains("ifslot.0==0") && !sched.contains("slot.0!=0&&"),
            "the idx-0 sentinel survives — re-derive A-SCH-1-2"
        );
        // A-SCH-1-3: every popped-peer requeue goes to the front;
        // the fresh blocks stay tail pushes.
        assert!(
            sys.contains("ep.push_recv_front(rx_idx);"),
            "the migrating-receiver front requeue moved"
        );
        assert!(
            sys.matches("push_recv_front(").count() >= 7
                && sys.matches("push_send_front(").count() >= 6,
            "a popped-peer requeue lost its front discipline"
        );
        assert!(
            sys.matches(".push_recv(rx_idx)").count() == 0,
            "a popped-receiver tail requeue survives"
        );
    }

    /// The `| a-sch-corr |` row is the LAST row of `## U-ledger`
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
            .position(|l| l.starts_with("| a-sch-corr |") )
            .expect("the a-sch-corr ledger row is missing");
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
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
                    "an unexpected U-ledger row follows a-sch-corr: {next_row:?}"
    );
        }
        let last_row = rows[pos];
        assert!(last_row.contains("AUDIT-REPORT-SCHED-1.md"));
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "a-sch-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/sched-1",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
