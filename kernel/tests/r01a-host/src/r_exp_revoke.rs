//! EXP lane `exp-revoke` (A-EXP-REV-1) — deep CDT subtree revocation
//! reaches blocked IPC waits.
//!
//! `SYS_CNODE_REVOKE` (row 23, NOT row 62 — row 62 is `SYS_DMA_MAP`)
//! already walked the full CDT subtree iteratively (`cdt.rs` revoke:
//! u16 post-order worklists, `valid = false`, unlink from parent, free
//! with generation bump on re-allocate) and swept every CNode slot whose
//! edge died. The gap this lane closes: a thread BLOCKED on a surviving
//! endpoint / notification through a cap the walk killed stayed queued,
//! so the authority outlived the revoke. The lane:
//!   * mints `SYS_ERR_IPC_REVOKED = u64::MAX - 20` (lapse-band floor);
//!   * stamps the authorizing cap's `(cdt_node, cdt_gen)` edge on the
//!     TCB at wait-bind (`ipc_wait_auth`, the `with_*_wait_mut` doors +
//!     the reply-recv fastpath);
//!   * snapshots stamped waits, keeps edges live-before/dead-after the
//!     ONE CDT guard, and cancels each still-linked wait through the
//!     identity-gated `remove_thread` (the linearization point — a
//!     popped / in-flight deposit wins);
//!   * every block site consumes `ipc_cap_revoked` after the cancelled
//!     consume and returns the typed word.
//!
//! Census pins + semantic pins on the real `cap/*.rs` + `ipc/*.rs`
//! sources and the host scheduler shim, plus the ipc-model I7 leg.
//! Software-model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle, CDT_NODE_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{stamp_wait_auth, wait_block_seq, CapabilitySpace};
    use crate::ipc::endpoint::ReceiveResult;
    use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::{BlockedOn, ThreadState, WaitAuth};
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const EP: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
    const EXPLORE: &str = "kernel/tests/ipc-model/src/explore.rs";
    const ADR: &str = "docs/adr/EXP-REVOKE-CDT.md";
    const AMEND: &str = "docs/ring0/decisions/A-EXP-REV-1-IPC-REVOKED.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_EXP_REVOKE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_EXP_REVOKE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/exp-revoke.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    /// Whitespace-free flattening (sibling convention).
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice a function body by signature needle → the matching `}` at
    /// depth zero.
    fn fn_body(src: &str, needle: &str) -> String {
        let pos = src.find(needle).unwrap_or_else(|| panic!("fn signature {needle}"));
        let bytes = src.as_bytes();
        let mut depth = 0i32;
        let mut start = None;
        for (i, b) in bytes.iter().enumerate().skip(pos) {
            match b {
                b'{' => {
                    depth += 1;
                    if start.is_none() {
                        start = Some(i);
                    }
                }
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return src[start.unwrap()..=i].to_string();
                    }
                }
                _ => {}
            }
        }
        panic!("unbalanced body for {needle}");
    }

    // ── host fixture ────────────────────────────────────────────────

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

    fn tcb<R>(idx: usize, f: impl FnOnce(&TestTcb) -> R) -> R {
        f(&THREADS[idx].lock().as_ref().expect("thread").tcb)
    }

    fn tcb_mut<R>(idx: usize, f: impl FnOnce(&mut TestTcb) -> R) -> R {
        f(&mut THREADS[idx].lock().as_mut().expect("thread").tcb)
    }

    const EP_SLOT: usize = 10;
    const CHILD_SLOT: usize = 11;
    const GRAND_SLOT: usize = 12;
    const NF_SLOT: usize = 20;
    const NF_CHILD_SLOT: usize = 21;

    struct Fx {
        space: Box<CapabilitySpace>,
        root: u64,
        ep_id: u64,
        ep: ObjectHandle,
    }

    /// Root CNode (self cap at slot 0) with an endpoint at slot 10, a
    /// derived child at 11 (copy of 10) and grandchild at 12 (copy of
    /// 11) — a three-deep CDT chain through the production copy path.
    fn fixture() -> Fx {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        reset_threads();
        for t in 0..4 {
            install_thread(t);
        }
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self capability");
        let ep_id = space.test_create_endpoint(root, EP_SLOT).expect("endpoint");
        let ep = space
            .test_handle_for(CapType::Endpoint, ep_id)
            .expect("endpoint handle");
        space.endpoint_mut(ep_id).expect("endpoint").set_self_handle(ep);
        space
            .test_copy_cap(root, EP_SLOT as u64, 0, CHILD_SLOT)
            .expect("derive child");
        space
            .test_copy_cap(root, CHILD_SLOT as u64, 0, GRAND_SLOT)
            .expect("derive grandchild");
        Fx { space, root, ep_id, ep }
    }

    fn slot_cap(fx: &Fx, slot: usize) -> Capability {
        fx.space.test_slot_cap(fx.root, slot).expect("slot cap")
    }

    /// The production receive door shape: seq read → `receive` (binds,
    /// stamps BlockedOnReceive, pushes) → stamp the authorizing edge.
    fn bind_recv(fx: &mut Fx, tid: usize, auth_slot: usize) {
        let cap = slot_cap(fx, auth_slot);
        let before = wait_block_seq(tid);
        let r = fx.space.endpoint_mut(fx.ep_id).expect("endpoint").receive(tid);
        assert!(matches!(r, ReceiveResult::Blocked), "receive did not block");
        stamp_wait_auth(tid, &cap, BlockedOn::Endpoint(fx.ep), before, false);
    }

    fn recv_linked(fx: &mut Fx, tid: usize) -> bool {
        // remove + re-push is intrusive; probe via the head walk instead.
        let ep = fx.space.endpoint_mut(fx.ep_id).expect("endpoint");
        let mut cur = ep.recv_head();
        let mut hops = 0;
        while let Some(i) = cur {
            if i == tid {
                return true;
            }
            hops += 1;
            if hops > 16 {
                break;
            }
            cur = tcb(i, |t| t.next_blocked);
        }
        false
    }

    // ── A. wire word + census ───────────────────────────────────────

    /// The minted word, both mirrors, the band floor, and distinctness
    /// against every other `SYS_ERR_*` in the shared alphabet.
    #[test]
    fn revoked_word_minted_distinct_and_floors_band() {
        use crate::syscall_abi as sa;
        assert_eq!(sa::SYS_ERR_IPC_REVOKED, u64::MAX - 20);
        assert_eq!(sa::LAPSE_BAND_FLOOR, sa::SYS_ERR_IPC_REVOKED);
        assert!(sa::is_lapse_word(sa::SYS_ERR_IPC_REVOKED));
        assert!(!sa::is_lapse_word(u64::MAX - 21));
        assert_eq!(
            crate::syscall::abi::SYS_ERR_IPC_REVOKED,
            sa::SYS_ERR_IPC_REVOKED,
            "kernel mirror drifted"
        );
        let shared = read_anchor(SHARED_ABI);
        let mut seen = std::collections::BTreeMap::new();
        for line in shared.lines() {
            let l = line.trim();
            if let Some(rest) = l.strip_prefix("pub const SYS_ERR_") {
                let name = rest.split(':').next().unwrap().to_string();
                let rhs = l.split('=').nth(1).unwrap_or("").trim().trim_end_matches(';');
                if let Some(k) = rhs.strip_prefix("u64::MAX - ") {
                    let k: u64 = k.trim().parse().expect("offset");
                    if let Some(prev) = seen.insert(k, name.clone()) {
                        panic!("SYS_ERR offset {k} shared by {prev} and {name}");
                    }
                }
            }
        }
        assert_eq!(seen.get(&20).map(String::as_str), Some("IPC_REVOKED"));
        let kabi = flat(&read_anchor(KERNEL_ABI));
        assert!(kabi.contains("pubconstSYS_ERR_IPC_REVOKED:u64=u64::MAX-20;"));
    }

    /// Every block site that consumes `ipc_wait_cancelled` consumes
    /// `ipc_cap_revoked` right after it (14 sites), and the consume
    /// helper routes through the scheduler take.
    #[test]
    fn every_block_site_consumes_revoked() {
        let src = flat(&read_anchor(SYSCALL));
        let revoked = src
            .matches("ifipc_cap_revoked(){returnSYS_ERR_IPC_REVOKED;}")
            .count();
        let paired = src
            .matches("ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}ifipc_cap_revoked(){returnSYS_ERR_IPC_REVOKED;}")
            .count();
        let cancelled = src
            .matches("ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}")
            .count();
        assert_eq!(revoked, 14, "revoked consume census drifted");
        assert_eq!(cancelled, 14, "cancelled consume census drifted");
        assert_eq!(paired, 13, "one-liner pair census drifted (+1 SYS_WAIT multi-line)");
        assert!(src.contains("fnipc_cap_revoked()->bool{scheduler::take_ipc_cap_revoked()}"));
    }

    /// The waiting doors: 10 endpoint self-binds + 1 notification wait
    /// in the dispatcher, the reply-recv fastpath stamps in-line.
    #[test]
    fn wait_doors_stamp_authority() {
        let src = flat(&read_anchor(SYSCALL));
        assert_eq!(src.matches("with_endpoint_wait_mut(&endpoint_cap,").count(), 10);
        assert_eq!(src.matches("with_notification_wait_mut(&notif_cap,current_idx,").count(), 1);
        let fp = flat(&read_anchor(FASTPATH));
        let i = fp.find("ep.push_recv(current_idx)").expect("fastpath push");
        let win = &fp[i.saturating_sub(400)..(i + 600).min(fp.len())];
        assert!(win.contains("wait_block_seq(current_idx)"));
        assert!(win.contains("stamp_wait_auth(current_idx,&endpoint_cap,"));
        // F-EXP-REV-1: the fastpath park is the ONE frame-resume stamp;
        // both dispatcher doors stamp `false`.
        assert!(win.contains("seq_before,//F-EXP-REV-1:thisparkresumesthrough//`fastpath_resume_trampoline`(switch_ctxabove).true,);"));
        let space = flat(&read_anchor(SPACE_RS));
        assert!(space.contains("pubfnwith_endpoint_wait_mut<F,R>(cap:&Capability,waiter_idx:usize,f:F)->Option<R>"));
        assert!(space.contains("pubfnwith_notification_wait_mut<F,R>(cap:&Capability,waiter_idx:usize,f:F)->Option<R>"));
        assert!(space.contains("ifcap.cdt_node==CDT_NODE_NONE{return;}"));
        assert_eq!(space.matches("seq_before,false,);Some(result)").count(), 2);
    }

    /// Bind clears the auth (fresh wait) except on a front requeue
    /// (restore), and the TCB carries both fields.
    #[test]
    fn bind_resets_and_front_requeue_restores() {
        let ep = flat(&read_anchor(EP));
        assert!(ep.contains("fnprepare_waiter(&mutself,thread_idx:usize,restore:bool)->bool"));
        assert!(ep.contains("if!restore{entry.tcb.ipc_wait_auth=None;entry.tcb.ipc_cap_revoked=false;}"));
        assert_eq!(ep.matches("self.prepare_waiter(thread_idx,false)").count(), 2);
        assert_eq!(ep.matches("self.prepare_waiter(thread_idx,true)").count(), 2);
        let nf = flat(&read_anchor(NOTIF));
        assert!(nf.contains("entry.tcb.ipc_wait_auth=None;"));
        assert!(nf.contains("entry.tcb.ipc_cap_revoked=false;"));
        let tcb = flat(&read_anchor(TCB));
        assert!(tcb.contains("pubcdt_node:u32,pubcdt_gen:u32,pubobject:BlockedOn,"));
        assert!(tcb.contains("pubstructWaitAuth{"));
        assert!(tcb.contains("pubframe_resume:bool,}"));
        assert!(tcb.contains("pubipc_wait_auth:Option<WaitAuth>,"));
        assert!(tcb.contains("pubipc_cap_revoked:bool,"));
    }

    /// The walk order inside `revoke_cap_in_slot`: snapshot BEFORE the
    /// CDT guard (THREADS never nests inside CDT), live-before filter,
    /// the ONE walk, dead-after filter, sweep, drop, reclaim, claims,
    /// THEN the cancel.
    #[test]
    fn revoke_walk_order() {
        let src = read_anchor(SPACE_RS);
        let body = flat(&fn_body(&src, "pub(crate) fn revoke_cap_in_slot("));
        let at = |n: &str| body.find(n).unwrap_or_else(|| panic!("missing {n}"));
        let snap = at("Self::snapshot_wait_auth(&mutauth_watch);");
        let lock = at("letmutcdt=CDT.lock();");
        let live = at("auth_watch.retain(|w|cdt.is_valid_at(w.auth.cdt_node,w.auth.cdt_gen));");
        let walk = at("cdt.revoke(cdt_node);");
        let dead = at("auth_watch.retain(|w|!cdt.is_valid_at(w.auth.cdt_node,w.auth.cdt_gen));");
        let drop_ = at("drop(cdt);");
        let claims = at("self.resolve_swept_claims(&released,&anchor_dead);");
        let cancel = at("self.cancel_revoked_waits(&auth_watch);");
        assert!(snap < lock && lock < live && live < walk && walk < dead);
        assert!(dead < drop_ && drop_ < claims && claims < cancel);
        assert_eq!(body.matches("CDT.lock()").count(), 1, "one CDT guard");
    }

    /// The cancel discipline: snapshot identity, pre-check BEFORE the
    /// unlink (never stranded), identity-gated unlink, re-check under
    /// the arming hold, destroy-wake shape.
    #[test]
    fn cancel_discipline_anchors() {
        let src = read_anchor(SPACE_RS);
        let body = flat(&fn_body(&src, "fn cancel_revoked_waits("));
        let at = |n: &str| body.find(n).unwrap_or_else(|| panic!("missing {n}"));
        let ident = at("iflive!=Some((Some(w.auth.object),w.seq,Some(w.auth))){continue;}");
        let pre = at("if!pre{continue;}");
        let unlink = at("endpoint.remove_thread(w.idx)");
        let nunlink = at("notification.remove_thread(w.idx)");
        let recheck = at("Some(entry)ifcancellable(entry)=>{");
        // F-EXP-REV-1: frame-resume waits get the word in the parked
        // frame; slowpath waits get the flag the consume chain reads.
        let frame = at("ifw.auth.frame_resume{crate::sched::scheduler::deliver_parked_frame_rax(&mutentry.tcb,veridian_shared::syscall_abi::SYS_ERR_IPC_REVOKED,);}else{entry.tcb.ipc_cap_revoked=true;}entry.tcb.ipc_deadline=0;true}");
        assert!(recheck < frame);
        assert!(body.contains("(!w.auth.frame_resume||crate::sched::scheduler::parked_frame_present(&entry.tcb))"));
        let wake = at("crate::sched::scheduler::unblock_thread(w.idx);");
        assert!(ident < pre && pre < unlink && unlink < nunlink && nunlink < recheck && recheck < wake);
        for guard in [
            "!entry.tcb.dying",
            "!entry.tcb.ipc_timed_out",
            "!entry.tcb.ipc_object_destroyed",
            "!entry.tcb.ipc_wait_cancelled",
            "entry.tcb.pending_ipc.is_none()",
            "entry.tcb.reply_thread.is_none()",
        ] {
            assert!(body.contains(guard), "cancellable lost {guard}");
        }
        let sched = flat(&read_anchor(SCHED));
        let take = fn_body(&read_anchor(SCHED), "pub fn take_ipc_cap_revoked() -> bool");
        let take = flat(&take);
        assert!(take.contains("ifentry.tcb.pending_ipc.is_some()||entry.tcb.reply_thread.is_some(){returnfalse;}"));
        assert!(take.contains("crate::cap::space::remove_thread_from_ipc_queues(idx);"));
        // the three sibling takes clear the revoked flag too.
        assert!(sched.matches("entry.tcb.ipc_cap_revoked=false;").count() >= 3);
    }

    // ── B. semantic host pins (real cap/ipc sources) ────────────────

    /// Deep walk: a waiter authorized by the GRANDCHILD is cancelled
    /// when the CHILD is revoked; the endpoint survives through the
    /// parent cap; the wait is unlinked, flagged, woken.
    #[test]
    fn revoke_cancels_descendant_authorized_wait() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        bind_recv(&mut fx, 1, GRAND_SLOT);
        let grand = slot_cap(&fx, GRAND_SLOT);
        assert_eq!(
            tcb(1, |t| t.ipc_wait_auth),
            Some(WaitAuth {
                cdt_node: grand.cdt_node,
                cdt_gen: grand.cdt_gen,
                object: BlockedOn::Endpoint(fx.ep),
                frame_resume: false,
            }),
            "bind did not stamp the authorizing edge"
        );
        assert!(recv_linked(&mut fx, 1));
        fx.space.test_revoke_cap(fx.root, CHILD_SLOT as u64).expect("revoke child");
        assert!(fx.space.test_slot_cap(fx.root, CHILD_SLOT).is_none());
        assert!(fx.space.test_slot_cap(fx.root, GRAND_SLOT).is_none());
        assert!(fx.space.test_slot_cap(fx.root, EP_SLOT).is_some());
        assert!(fx.space.test_endpoint_exists(fx.ep_id), "endpoint must survive");
        assert!(!recv_linked(&mut fx, 1), "revoked wait still queued");
        assert!(tcb(1, |t| t.ipc_cap_revoked), "flag not armed");
        assert_eq!(tcb(1, |t| t.state), ThreadState::Ready, "not woken");
        assert_eq!(tcb(1, |t| t.ipc_deadline), 0);
        assert!(!tcb(1, |t| t.ipc_object_destroyed || t.ipc_wait_cancelled));
    }

    /// A waiter authorized by an edge OUTSIDE the killed subtree (the
    /// parent) is untouched; a second waiter inside it is cancelled.
    #[test]
    fn revoke_spares_waits_outside_subtree() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        bind_recv(&mut fx, 1, EP_SLOT);
        bind_recv(&mut fx, 2, CHILD_SLOT);
        fx.space.test_revoke_cap(fx.root, CHILD_SLOT as u64).expect("revoke child");
        assert!(recv_linked(&mut fx, 1), "outside-subtree wait was cut");
        assert!(!tcb(1, |t| t.ipc_cap_revoked));
        assert_eq!(tcb(1, |t| t.state), ThreadState::BlockedOnReceive);
        assert!(!recv_linked(&mut fx, 2));
        assert!(tcb(2, |t| t.ipc_cap_revoked));
        assert_eq!(tcb(2, |t| t.state), ThreadState::Ready);
    }

    /// Interleaving: a wait a peer already POPPED (deposit in flight —
    /// node off the queue, binding still standing) is never cancelled:
    /// the identity-gated unlink misses, the deposit wins.
    #[test]
    fn popped_in_flight_wait_is_not_cancelled() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        bind_recv(&mut fx, 1, GRAND_SLOT);
        // The peer's pop claim: the node leaves the queue under CAP_SPACE.
        assert!(fx.space.endpoint_mut(fx.ep_id).unwrap().remove_thread(1));
        fx.space.test_revoke_cap(fx.root, CHILD_SLOT as u64).expect("revoke child");
        assert!(!tcb(1, |t| t.ipc_cap_revoked), "cancel raced past the pop");
        assert_eq!(tcb(1, |t| t.state), ThreadState::BlockedOnReceive);
    }

    /// Interleaving: a committed install standing on a still-linked
    /// wait (pending deposit / reply link) refuses at the PRE-check —
    /// the wait is left linked (never unlinked-without-wake).
    #[test]
    fn committed_install_refuses_before_unlink() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        bind_recv(&mut fx, 1, GRAND_SLOT);
        tcb_mut(1, |t| t.reply_thread = Some(3));
        fx.space.test_revoke_cap(fx.root, CHILD_SLOT as u64).expect("revoke child");
        assert!(recv_linked(&mut fx, 1), "pre-check stranded the wait");
        assert!(!tcb(1, |t| t.ipc_cap_revoked));
        assert_eq!(tcb(1, |t| t.state), ThreadState::BlockedOnReceive);
        tcb_mut(1, |t| {
            t.reply_thread = None;
            t.ipc_timed_out = true;
        });
        // a second wait class already fired: same refusal.
        bind_recv(&mut fx, 2, EP_SLOT);
        assert!(recv_linked(&mut fx, 1));
    }

    /// Stale instance: a wait re-bound after the stamp (fresh seq, auth
    /// cleared by the non-restore bind) carries no authority; the
    /// revoke does not touch it.
    #[test]
    fn rebind_clears_authority() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        bind_recv(&mut fx, 1, GRAND_SLOT);
        assert!(fx.space.endpoint_mut(fx.ep_id).unwrap().remove_thread(1));
        let seq0 = tcb(1, |t| t.ipc_block_seq);
        fx.space.endpoint_mut(fx.ep_id).unwrap().push_recv(1);
        assert_eq!(tcb(1, |t| t.ipc_block_seq), seq0 + 1);
        assert_eq!(tcb(1, |t| t.ipc_wait_auth), None, "fresh bind kept stale auth");
        fx.space.test_revoke_cap(fx.root, CHILD_SLOT as u64).expect("revoke child");
        assert!(recv_linked(&mut fx, 1));
        assert!(!tcb(1, |t| t.ipc_cap_revoked));
    }

    /// Front requeue (consume-side re-anchor) CARRIES the authority —
    /// the same wait, re-linked, is still revocable.
    #[test]
    fn front_requeue_carries_authority() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        bind_recv(&mut fx, 1, GRAND_SLOT);
        let auth = tcb(1, |t| t.ipc_wait_auth);
        assert!(fx.space.endpoint_mut(fx.ep_id).unwrap().remove_thread(1));
        fx.space.endpoint_mut(fx.ep_id).unwrap().push_recv_front(1);
        assert_eq!(tcb(1, |t| t.ipc_wait_auth), auth, "front requeue dropped auth");
        fx.space.test_revoke_cap(fx.root, CHILD_SLOT as u64).expect("revoke child");
        assert!(!recv_linked(&mut fx, 1));
        assert!(tcb(1, |t| t.ipc_cap_revoked));
    }

    /// F-EXP-REV-1 (defect pin, green after the corrective): a recv wait
    /// the REPLY_RECV fastpath parked resumes through
    /// `fastpath_resume_trampoline`, which pops the saved frame and runs
    /// no consume chain. The cancel must land SYS_ERR_IPC_REVOKED in the
    /// parked frame's `rax` and must NOT leave `ipc_cap_revoked` armed
    /// (a stale flag would leak into the thread's next wait). A
    /// frame-resume wait with no bound frame is refused before unlink.
    #[test]
    fn fastpath_parked_wait_gets_frame_word() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        let cap = slot_cap(&fx, GRAND_SLOT);
        tcb_mut(1, |t| t.syscall_frame = 0xffff_8000_0000_1000);
        let before = wait_block_seq(1);
        let r = fx.space.endpoint_mut(fx.ep_id).unwrap().receive(1);
        assert!(matches!(r, ReceiveResult::Blocked));
        stamp_wait_auth(1, &cap, BlockedOn::Endpoint(fx.ep), before, true);
        assert_eq!(tcb(1, |t| t.ipc_wait_auth.map(|a| a.frame_resume)), Some(true));
        // a second frame-resume wait whose frame binding is gone.
        let before2 = wait_block_seq(2);
        let r = fx.space.endpoint_mut(fx.ep_id).unwrap().receive(2);
        assert!(matches!(r, ReceiveResult::Blocked));
        stamp_wait_auth(2, &cap, BlockedOn::Endpoint(fx.ep), before2, true);
        fx.space.test_revoke_cap(fx.root, CHILD_SLOT as u64).expect("revoke child");
        assert!(!recv_linked(&mut fx, 1), "fastpath-parked wait still queued");
        assert_eq!(
            tcb(1, |t| t.parked_frame_rax),
            Some(crate::syscall::abi::SYS_ERR_IPC_REVOKED),
            "typed word not delivered into the parked frame"
        );
        assert!(!tcb(1, |t| t.ipc_cap_revoked), "stale flag left for the next wait");
        assert_eq!(tcb(1, |t| t.state), ThreadState::Ready);
        assert!(recv_linked(&mut fx, 2), "frameless frame-resume wait stranded");
        assert_eq!(tcb(2, |t| t.parked_frame_rax), None);
        assert_eq!(tcb(2, |t| t.state), ThreadState::BlockedOnReceive);
    }

    /// A CDT-less cap stamps nothing (it can never be revoked), and a
    /// stamp whose seq did not move (no fresh bind) is refused.
    #[test]
    fn cdt_less_cap_and_unmoved_seq_stamp_nothing() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        let mut bare = slot_cap(&fx, EP_SLOT);
        bare.cdt_node = CDT_NODE_NONE;
        let before = wait_block_seq(1);
        let _ = fx.space.endpoint_mut(fx.ep_id).unwrap().receive(1);
        stamp_wait_auth(1, &bare, BlockedOn::Endpoint(fx.ep), before, false);
        assert_eq!(tcb(1, |t| t.ipc_wait_auth), None, "CDT-less cap stamped");
        let real = slot_cap(&fx, GRAND_SLOT);
        let now = wait_block_seq(1);
        stamp_wait_auth(1, &real, BlockedOn::Endpoint(fx.ep), now, false);
        assert_eq!(tcb(1, |t| t.ipc_wait_auth), None, "unmoved seq stamped");
        // wrong object: refused as well.
        stamp_wait_auth(
            1,
            &real,
            BlockedOn::Endpoint(ObjectHandle { id: fx.ep.id, generation: fx.ep.generation + 1 }),
            before,
            false,
        );
        assert_eq!(tcb(1, |t| t.ipc_wait_auth), None, "foreign object stamped");
    }

    /// An authority edge already dead BEFORE this walk is not charged
    /// to it (live-before filter) — the wait stays linked.
    #[test]
    fn predead_edge_not_charged() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        bind_recv(&mut fx, 1, GRAND_SLOT);
        tcb_mut(1, |t| {
            let a = t.ipc_wait_auth.as_mut().unwrap();
            a.cdt_gen = a.cdt_gen.wrapping_add(7);
        });
        fx.space.test_revoke_cap(fx.root, CHILD_SLOT as u64).expect("revoke child");
        assert!(recv_linked(&mut fx, 1));
        assert!(!tcb(1, |t| t.ipc_cap_revoked));
    }

    /// Notification wait: a WAIT bound through a derived notification
    /// cap is cancelled when that cap is revoked; the object survives.
    #[test]
    fn notification_wait_cancelled_on_revoke() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        let nf_id = fx.space.test_create_notification(fx.root, NF_SLOT).expect("notification");
        let nh = fx
            .space
            .test_handle_for(CapType::Notification, nf_id)
            .expect("notification handle");
        fx.space.notification_mut(nf_id).unwrap().set_self_handle(nh);
        fx.space
            .test_copy_cap(fx.root, NF_SLOT as u64, 0, NF_CHILD_SLOT)
            .expect("derive notification child");
        let cap = slot_cap(&fx, NF_CHILD_SLOT);
        let before = wait_block_seq(2);
        assert_eq!(fx.space.notification_mut(nf_id).unwrap().wait(2), None);
        stamp_wait_auth(2, &cap, BlockedOn::Notification(nh), before, false);
        assert!(tcb(2, |t| t.ipc_wait_auth.is_some()));
        fx.space.test_revoke_cap(fx.root, NF_CHILD_SLOT as u64).expect("revoke nf child");
        assert!(tcb(2, |t| t.ipc_cap_revoked));
        assert_eq!(tcb(2, |t| t.state), ThreadState::Ready);
        assert!(!fx.space.notification_mut(nf_id).unwrap().remove_thread(2), "still linked");
    }

    /// Destroy wins: revoking the ROOT cap of the endpoint kills every
    /// cap; the reclaim pass drains the waiter with OBJECT_DESTROYED
    /// first, and the revoke cancel never double-wakes it.
    #[test]
    fn destroy_outranks_revoke() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut fx = fixture();
        bind_recv(&mut fx, 1, GRAND_SLOT);
        fx.space.test_revoke_cap(fx.root, EP_SLOT as u64).expect("revoke root");
        assert!(fx.space.test_slot_cap(fx.root, EP_SLOT).is_none());
        assert!(!fx.space.test_endpoint_exists(fx.ep_id), "last cap died: object reclaimed");
        assert!(tcb(1, |t| t.ipc_object_destroyed), "destroyed without the typed flag");
        assert!(!tcb(1, |t| t.ipc_cap_revoked), "double wake class");
        assert_eq!(tcb(1, |t| t.state), ThreadState::Ready);
    }

    // ── C. model leg (I7) ───────────────────────────────────────────

    /// Directed trace: bind a recv wait, revoke it, consume → Revoked,
    /// invariants clean at every step; and a revoke on a popped wait
    /// is disabled.
    #[test]
    fn model_i7_directed_and_bounded() {
        use veridian_ipc_model::{self as m, Action, Dir, Obj, WaitState};
        let mut s = m::Model::new();
        s.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        assert!(m::explore::check(&s).is_empty());
        assert!(s.revoke_ok(0), "queued wait must be revocable");
        s.step(Action::Revoke { wait: 0 });
        assert!(m::explore::check(&s).is_empty(), "{:?}", m::explore::check(&s));
        assert!(s.is_enabled(&Action::Consume { wait: 0 }));
        s.step(Action::Consume { wait: 0 });
        assert_eq!(s.wait(0).map(|w| w.state), Some(WaitState::Revoked));
        assert!(m::explore::check(&s).is_empty());
        // popped wait: the send matches the queued recv → not revocable.
        let mut p = m::Model::new();
        p.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        p.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert!(!p.revoke_ok(0), "popped wait revocable");
        let x = m::explore_bounded(60_000);
        assert!(x.violations.is_empty(), "violations: {:?}", x.violations);
        let model = flat(&read_anchor(MODEL));
        assert!(model.contains("Revoke{wait:WaitId}"));
        let explore = read_anchor(EXPLORE);
        for n in ["I7 revoke-wrong-instance", "I7 revoke-over-delivery", "I7 revoke-count", "I7 revoke-stranded"] {
            assert!(explore.contains(n), "explorer lost {n}");
        }
    }

    // ── D. bookkeeping ──────────────────────────────────────────────

    /// TRACK-U END row, lib.rs sorted admits + END decl, R0_14 cells at
    /// live recount, docs + sidecar, freeze doc + manifest.
    #[test]
    fn evidence_and_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let rows: Vec<&str> = tracker.lines().filter(|l| l.starts_with("| ")).collect();
        assert_eq!(rows.len(), 523, "TRACK-U `| ` census (522 + this END row)");
        let own = rows
            .iter()
            .find(|l| l.starts_with("| exp-revoke |"))
            .expect("own row");
        assert!(own.contains("exp/cdt-revoke-cascade") && own.contains("A-EXP-REV-1"));
        let last = rows.last().unwrap();
        assert!(last.starts_with("| exp-revoke |") || successor_admits(last), "END row drifted");
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_exp_revoke\""), "MODS admit");
        assert!(lib.contains("\"| exp-revoke |\""), "ROWS admit");
        let last_mod = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_exp_revoke;" || successor_admits(last_mod));
        let r0 = read_anchor(R0_14);
        let total = r0.lines().find(|l| l.contains("**total**")).expect("total row");
        assert_eq!(loc_cell(total), cluster_loc("kernel/src"), "R0_14 total drifted");
        for (label, rel) in [
            ("| `cap/`", "kernel/src/cap"),
            ("| `sched/`", "kernel/src/sched"),
            ("| `ipc/`", "kernel/src/ipc"),
            ("| `syscall/`", "kernel/src/syscall"),
            ("| `arch/`", "kernel/src/arch"),
        ] {
            let row = r0.lines().find(|l| l.starts_with(label)).unwrap_or_else(|| panic!("{label}"));
            assert_eq!(loc_cell(row), cluster_loc(rel), "R0_14 {label} drifted");
        }
        assert!(r0.contains("Re-aim (exp-revoke)"));
        for (doc, needles) in [
            (ADR, &["row 23", "row 62", "SYS_ERR_IPC_REVOKED", "Rejected"][..]),
            (AMEND, &["A-EXP-REV-1", "u64::MAX - 20", "LAPSE_BAND_FLOOR"][..]),
            (REVIEW_DOC, &["F-EXP-REV-1", "Verdict"][..]),
            (CORR_DOC, &["F-EXP-REV-1", "Closed"][..]),
            (SIDECAR, &["BASE:", "BRANCH: exp/cdt-revoke-cascade", "GATES:"][..]),
            (FREEZE, &["A-EXP-REV-1", "SYS_ERR_IPC_REVOKED"][..]),
            (MANIFEST, &["SYS_ERR_IPC_REVOKED"][..]),
        ] {
            assert!(anchor_path(doc).exists(), "{doc} missing");
            let body = read_anchor(doc);
            for n in needles {
                assert!(body.contains(n), "{doc} missing {n}");
            }
        }
    }

    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .expect("loc cell")
            .trim()
            .replace(',', "")
            .replace('*', "")
            .parse()
            .expect("loc parse")
    }

    fn cluster_loc(rel: &str) -> u64 {
        let root = crate::source_pins::repo_root();
        let mut loc = 0u64;
        let mut stack = vec![root.join(rel)];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(dir).expect("cluster walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count() as u64;
                }
            }
        }
        loc
    }
}
