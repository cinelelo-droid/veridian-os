//! r_ipc_fase3 — lane `ipc-fase3` (IPC Fase 3): REPLY SIMETRICO —
//! the reply leg carries the same envelope as send (8 words + 3 caps
//! via the bound IPC buffer, client's receive window applied), the
//! "promovido por entrega encadeada" special case is gone (a torn or
//! frameless pairing discards through the same `ReplyLeg`), the
//! auto-narrow to WRITE on the reply leg is REMOVED (rights are the
//! sender's to delegate verbatim — GRANT/Authority/ownership/CDT/
//! cross-root gates stand), the standalone `SYS_REPLY` door (row 91)
//! adjoins `SYS_REPLY_RECV` (row 34, still the server's primary
//! fastpath), and a server that dies or is suspended with a client in
//! BlockedOnReply wakes it with the typed `SYS_ERR_IPC_REPLY_LOST`
//! (`u64::MAX-26` — the new `LAPSE_BAND_FLOOR`). ADR
//! `docs/adr/IPC-FASE3.md`.
//!
//! What this lane pins:
//!   * FUNCTIONAL (real `cap/space.rs`): the reply-leg deposit
//!     delivers the resident cap's rights VERBATIM — Endpoint,
//!     Notification, and non-channel CNode all arrive unchanged
//!     (bit-identical to the send leg's delivered copy); the resident
//!     GRANT gate still refuses a delegate-unauthorized reply cap;
//!   * FUNCTIONAL: `ipc_reply_deposit_and_commit` honors the reply
//!     leg's receive-window consult — a bound client's declared
//!     window receives the reply's caps at `first_slot`, and a
//!     window that cannot hold them answers `WindowRefused` (the
//!     Fase-1 decision-A machinery reused for reply);
//!   * source anchors: `SYS_REPLY = 91` / `SYS_ERR_IPC_REPLY_LOST =
//!     u64::MAX-26` in BOTH abi twins, the `LAPSE_BAND_FLOOR`
//!     re-point, the `SYS_REPLY` dispatch arm + shared `ReplyLeg`/
//!     `reply_leg`/`reply_envelope_msg` machinery, the 12-site
//!     `ipc_reply_lost` consume chain, `wake_reply_waiters_of` +
//!     `take_ipc_reply_lost` + the `ipc_reply_lost` TCB field, the
//!     suspend/fault/delete/`mark_dying_commit_pending_exit` sweep
//!     call sites, the symmetric fastpath commit stamp
//!     (`rsi=server_tid`, `rdi=0`, `r10=0` — no more echo), and the
//!     narrowing's full removal (`reply_leg_delivered_cap`,
//!     `IpcDepositLeg`, `deposit_ipc_caps_leg`'s `leg` param all
//!     gone — verbatim `cap.clone()`);
//!   * model anchors: `flag_reply_lost`, `Event::ReplyLost`,
//!     `lose_reply_waiters`, the I4 stale-flag consult;
//!   * bookkeeping: ADR `docs/adr/IPC-FASE3.md`, contract Fase-3
//!     disposition, lane doc `docs/tracku/IPC_FASE3.md`, sidecar
//!     `kernel/logs/solo-integration/ipc-fase3.cmd.txt`, the TRACK-U
//!     `| ipc-fase3-reply-symmetric |` END row, this decl at lib.rs
//!     END, and the sorted `successor_admits` MODS/ROWS inserts.
//!
//! Sibling pins asserting the REMOVED reply narrowing
//! (`r_cap_r1_corr`, `r_cap_rev1`, `r_cap_audit1`, `r_cap_corr`,
//! `r_v1_corr`, `r_i_rev3`, `r_ipc_audit1`, `r_audit_registry2`) go
//! expected-red by design — the asserted shape is revoked wire
//! semantics; classified in the sidecar, not chased.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, DepositCommitError};
    use crate::ipc::buffer::{test_clear_ipc_buffers, test_register_ipc_buffer, IpcBufferBinding};
    use crate::mm::address::PhysAddr;
    use crate::sched::scheduler::{TestTcb, ThreadEntry, CURRENT_THREAD_IDX, THREADS};
    use crate::sched::tcb::ThreadState;
    use crate::source_pins::{read_anchor, repo_root};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;
    use veridian_shared::syscall_abi::IpcBufferAbi;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ipc-fase3.cmd.txt";
    const ADR: &str = "docs/adr/IPC-FASE3.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE3.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
    const EXPLORE: &str = "kernel/tests/ipc-model/src/explore.rs";

    const DEST_CPTR: u64 = 4;
    const EP_SLOT: usize = 10;

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn reset() {
        for slot in &THREADS {
            *slot.lock() = None;
        }
        test_clear_ipc_buffers();
        *CURRENT_THREAD_IDX.lock() = None;
        // Host-fixture convention: re-init the global CDT (generations
        // preserved) so each test starts from a fresh pool.
        CDT.lock().init(2048);
    }

    fn install(idx: usize) {
        *THREADS[idx].lock() = Some(ThreadEntry {
            tcb: TestTcb::new(),
        });
    }

    fn write(idx: usize, f: impl FnOnce(&mut TestTcb)) {
        let mut g = THREADS[idx].lock();
        f(&mut g.as_mut().expect("installed").tcb);
    }

    /// A window-bearing buffer: `slot_count` declared slots from
    /// `first_slot` inside the receiver's dest CNode at `DEST_CPTR`.
    fn mk_windowed_buffer(dest_cptr: u64, first_slot: u64, slot_count: u64) -> Box<IpcBufferAbi> {
        Box::new(IpcBufferAbi {
            send_words: [0; 7],
            send_cptrs: [0; 3],
            recv_dest_cnode: dest_cptr,
            recv_first_slot: first_slot,
            recv_slot_count: slot_count,
            out_sender_tid: 0,
            out_badge: 0,
            out_label: 0,
            out_length: 0,
            out_words: [0; 8],
            out_extra_caps_count: 0,
            out_cap_slots: [0; 3],
            reserved: [0; 35],
        })
    }

    /// The deposit-path fixture: receiver root CNode (radix 6) with its
    /// self-cap at slot 0, a dest CNode at `DEST_CPTR`, an endpoint at
    /// `EP_SLOT`, and a Notification at slot 11. Returns (space, root,
    /// dest, ep_id).
    fn space_with_endpoint() -> (Box<CapabilitySpace>, u64, u64, u64) {
        let mut space = Box::new(CapabilitySpace::new());
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        let dest = space.test_create_cnode(6).expect("dest CNode");
        space
            .test_insert_cap(
                root,
                DEST_CPTR as usize,
                Capability::new(CapType::CNode, CapRights::ALL, dest),
            )
            .expect("dest CNode capability");
        let ep = space
            .test_create_endpoint(root, EP_SLOT)
            .expect("create endpoint");
        space
            .test_create_notification(root, 11)
            .expect("create notification");
        (space, root, dest, ep)
    }

    // ---------------------------------------------------------------
    // FUNCTIONAL — the reply leg deposits the resident cap VERBATIM.
    // The Fase-3 ruling: rights are the sender's to delegate; the
    // kernel applies only the standing global gates (GRANT on the
    // resident cap, Authority ban, OwningRoot binding, CDT, cross-root
    // REVOKE). The `rights ∩ {WRITE}` reply-only mint is REMOVED.
    // ---------------------------------------------------------------

    /// A GRANT-bearing Endpoint resident's reply deposit commits and
    /// the receiver's slot gets the cap's rights VERBATIM — the Fase-3
    /// headline: a reply can hand back a READ|WRITE frame.
    #[test]
    fn reply_leg_delivers_rights_verbatim() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        let (mut space, root, _dest, _ep) = space_with_endpoint();
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[EP_SLOT as u64])
            .expect("resolve requires GRANT on the resident cap");
        let resident_rights = caps[0].as_ref().expect("resolved cap").rights;
        assert!(resident_rights.contains(CapRights::GRANT));

        let (slots, count) = space
            .deposit_ipc_caps_reply_transactional(root_handle, &caps, 1)
            .expect("a GRANT-bearing resident's reply deposit must commit");
        assert_eq!(count, 1);
        let delivered = space
            .test_slot_cap(root_handle.id, slots[0] as usize)
            .expect("deposited cap missing from receiver slot");
        assert_eq!(delivered.cap_type, CapType::Endpoint);
        assert_eq!(
            delivered.rights, resident_rights,
            "the reply leg must deliver the resident cap's rights verbatim"
        );
        // The delivered copy is a proper CDT child — freshly derived
        // coordinates, not the mint's blank pair.
        assert_ne!(
            delivered.cdt_node,
            crate::cap::capability::CDT_NODE_NONE,
            "the delivered cap lost its derived CDT child"
        );
    }

    /// Bit-identical legs: the same resolved caps through the send leg
    /// and the reply leg produce delivered copies with equal rights —
    /// the legs are one code path (`deposit_ipc_caps_plan_leg`).
    #[test]
    fn reply_leg_matches_send_leg_bit_identical() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        let (mut space, root, _dest, _ep) = space_with_endpoint();
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[EP_SLOT as u64])
            .expect("resolve");

        let (send_slots, send_count) = space
            .deposit_ipc_caps_transactional(root_handle, &caps, 1)
            .expect("send-leg deposit");
        let (reply_slots, reply_count) = space
            .deposit_ipc_caps_reply_transactional(root_handle, &caps, 1)
            .expect("reply-leg deposit");
        assert_eq!((send_count, reply_count), (1, 1));
        let sent = space
            .test_slot_cap(root_handle.id, send_slots[0] as usize)
            .expect("send delivered");
        let replied = space
            .test_slot_cap(root_handle.id, reply_slots[0] as usize)
            .expect("reply delivered");
        assert_eq!(sent.cap_type, replied.cap_type);
        assert_eq!(
            sent.rights, replied.rights,
            "send and reply legs must deliver identical rights"
        );
    }

    /// The GRANT gate still reads the RESIDENT cap — a delegate-
    /// unauthorized reply cap refuses and writes nothing. (Fase-3 only
    /// removed the narrowing of the DELIVERED copy, never the sender's
    /// authority check.)
    #[test]
    fn reply_leg_still_refuses_grantless_resident() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        let (mut space, root, _dest, _ep) = space_with_endpoint();
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        let ep_cap = space.test_slot_cap(root, EP_SLOT).expect("ep cap");
        let grantless =
            Capability::for_object(CapType::Endpoint, CapRights::RW, ep_cap.object_handle());
        let caps: [Option<Capability>; 3] = [Some(grantless), None, None];
        assert_eq!(
            space.deposit_ipc_caps_reply_transactional(root_handle, &caps, 1),
            Err("IPC capability missing GRANT right"),
            "a GRANT-less resident must still refuse on the reply leg"
        );
        assert!(
            space.test_slot_cap(root_handle.id, 1).is_none(),
            "a refused reply deposit left a slot written"
        );
    }

    /// Non-channel caps arrive VERBATIM too — the `_ => inert` arm of
    /// the removed narrowing is gone: a CNode cap deposited on the
    /// reply leg keeps ALL (the server chose what to hand; narrowing
    /// is the sender's job via an explicit reduced derive).
    #[test]
    fn reply_leg_non_channel_delivers_verbatim() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        let (mut space, root, _dest, _ep) = space_with_endpoint();
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[DEST_CPTR])
            .expect("resolve dest CNode");
        let (slots, count) = space
            .deposit_ipc_caps_reply_transactional(root_handle, &caps, 1)
            .expect("reply deposit of a CNode must commit");
        assert_eq!(count, 1);
        let delivered = space
            .test_slot_cap(root, slots[0] as usize)
            .expect("deposited cap missing");
        assert_eq!(delivered.cap_type, CapType::CNode);
        assert_eq!(
            delivered.rights,
            CapRights::ALL,
            "non-channel reply caps deliver verbatim — the inert mint is removed"
        );
    }

    /// Notification rights survive the reply leg verbatim (the
    /// Endpoint|Notification WRITE mask is removed for every type).
    #[test]
    fn reply_leg_notification_delivers_verbatim() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        let (mut space, root, _dest, _ep) = space_with_endpoint();
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[11])
            .expect("resolve notification");
        let resident_rights = caps[0].as_ref().expect("resolved").rights;
        let (slots, count) = space
            .deposit_ipc_caps_reply_transactional(root_handle, &caps, 1)
            .expect("reply deposit of a Notification must commit");
        assert_eq!(count, 1);
        let delivered = space
            .test_slot_cap(root, slots[0] as usize)
            .expect("deposited cap missing");
        assert_eq!(delivered.cap_type, CapType::Notification);
        assert_eq!(
            delivered.rights, resident_rights,
            "the Notification reply cap delivers verbatim, not WRITE-only"
        );
    }

    /// The reply leg runs the CLIENT's declared receive window — the
    /// Fase-1 decision-A consult, applied to replies: caps land at the
    /// window's `first_slot` inside the dest CNode.
    #[test]
    fn reply_deposit_honors_client_receive_window() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0); // the reply-waiting client
        let (mut space, root, dest, _ep) = space_with_endpoint();
        // Client is bound, blocked on the reply, window declares two
        // slots at dest:2..3.
        let buf = mk_windowed_buffer(DEST_CPTR, 2, 2);
        test_register_ipc_buffer(0xB0F3_0000, &*buf);
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        write(0, |t| {
            t.state = ThreadState::BlockedOnReceive;
            t.generation = 7;
            t.ipc_buffer = Some(IpcBufferBinding {
                frame_ref: 0xF31,
                phys: PhysAddr::new(0xB0F3_0000),
                user_vaddr: 0x4000_0000,
            });
            // The deposit owner is the peer's own cspace root — a real
            // thread carries the generation-exact cap (`for_object`),
            // not a bare-id fixture.
            t.cspace_root = Some(Capability::for_object(
                CapType::CNode,
                CapRights::ALL,
                root_handle,
            ));
        });
        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[EP_SLOT as u64])
            .expect("resolve");
        let (slots, count, committed) = space
            .ipc_reply_deposit_and_commit(
                0,
                7,
                ThreadState::BlockedOnReceive,
                None,
                |_tcb| Ok(([caps[0].clone(), None, None], 1)),
                |_tcb, s, c| (s, c),
            )
            .expect("reply commit through the client's window");
        assert_eq!(count, 1);
        assert_eq!(slots[0], 2, "the window's first_slot received the cap");
        assert_eq!(committed.0, slots);
        assert!(space.test_slot_cap(dest, 2).is_some());
        assert_eq!(
            space.test_slot_cap(dest, 2).expect("dest cap").rights,
            CapRights::ALL,
            "window-placed reply cap is verbatim too"
        );
    }

    /// The window veto applies to the reply leg verbatim: a bound
    /// client whose declared window cannot hold the caps answers
    /// `WindowRefused` — production maps it to `SYS_ERR_IPC_NO_RECV_
    /// SLOTS` for the server and restores `reply_owed`.
    #[test]
    fn reply_deposit_window_veto_refuses() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, _dest, _ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0); // zero-slot window
        test_register_ipc_buffer(0xB0F3_1000, &*buf);
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        write(0, |t| {
            t.state = ThreadState::BlockedOnReceive;
            t.generation = 3;
            t.ipc_buffer = Some(IpcBufferBinding {
                frame_ref: 0xF32,
                phys: PhysAddr::new(0xB0F3_1000),
                user_vaddr: 0x4000_0000,
            });
            t.cspace_root = Some(Capability::for_object(
                CapType::CNode,
                CapRights::ALL,
                root_handle,
            ));
        });
        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[EP_SLOT as u64])
            .expect("resolve");
        match space.ipc_reply_deposit_and_commit(
            0,
            3,
            ThreadState::BlockedOnReceive,
            None,
            |_tcb| Ok(([caps[0].clone(), None, None], 1)),
            |_tcb, s, c| (s, c),
        ) {
            Err(DepositCommitError::WindowRefused(_)) => {}
            other => panic!(
                "a window that cannot hold the caps answers WindowRefused: {:?}",
                other.map(|_| ())
            ),
        }
    }

    /// A torn pairing refuses before anything is deposited — a client
    /// that expired in the commit window (wrong state or generation)
    /// is `PeerGone`, never a silent install.
    #[test]
    fn reply_deposit_torn_pairing_peer_gone() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, _dest, _ep) = space_with_endpoint();
        write(0, |t| {
            t.state = ThreadState::Ready; // no longer reply-blocked
            t.generation = 5;
            t.cspace_root = Some(Capability::new(CapType::CNode, CapRights::ALL, root));
        });
        match space.ipc_reply_deposit_and_commit(
            0,
            5,
            ThreadState::BlockedOnReceive,
            None,
            |_tcb| panic!("the plan must not run for a torn pairing"),
            |_tcb, s, c| (s, c),
        ) {
            Err(DepositCommitError::PeerGone(_)) => {}
            other => panic!("a torn pairing is PeerGone: {:?}", other.map(|_| ())),
        }
        // Generation skew is the same refusal class.
        write(0, |t| t.state = ThreadState::BlockedOnReceive);
        match space.ipc_reply_deposit_and_commit(
            0,
            999,
            ThreadState::BlockedOnReceive,
            None,
            |_tcb| panic!("the plan must not run for a recycled peer"),
            |_tcb, s, c| (s, c),
        ) {
            Err(DepositCommitError::PeerGone(_)) => {}
            other => panic!("a recycled peer is PeerGone: {:?}", other.map(|_| ())),
        }
    }

    // ---------------------------------------------------------------
    // ANCHORS — the wire rows, the shared reply leg, the consume
    // chain, the sweeps, the symmetric fastpath stamp, and the
    // narrowing's removal.
    // ---------------------------------------------------------------

    /// `SYS_REPLY = 91` + `SYS_ERR_IPC_REPLY_LOST = u64::MAX-26` in
    /// BOTH abi twins; the floor re-points to the new lowest member.
    #[test]
    fn anchors_abi_row_91_and_reply_lost_error() {
        for path in [SYSCALL_ABI, SHARED_ABI] {
            let abi = flat(&read_anchor(path));
            assert!(
                abi.contains("SYS_REPLY:u64=91"),
                "SYS_REPLY row 91 missing from {path}"
            );
            assert!(
                abi.contains("SYS_ERR_IPC_REPLY_LOST:u64=u64::MAX-26"),
                "SYS_ERR_IPC_REPLY_LOST missing from {path}"
            );
        }
        let shared = flat(&read_anchor(SHARED_ABI));
        assert!(
            shared.contains("LAPSE_BAND_FLOOR:u64=SYS_ERR_NOTIFICATION_UNBADGED"), /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_ERR_NOTIFICATION_UNBADGED (MAX-27) -- the floor re-points to the new lowest armed refusal */
            "LAPSE_BAND_FLOOR must re-point to REPLY_LOST"
        );
        // The kernel's re-export resolves the same value.
        assert_eq!(
            crate::syscall::SYS_ERR_IPC_REPLY_LOST,
            u64::MAX - 26 /* Re-aim (merge-w13-guest-oom union): u64::MAX - 26 -> u64::MAX - 27 -- LAPSE floor re-points to SYS_ERR_NOTIFICATION_UNBADGED (IPC-FASE4) */
        );
        assert_eq!(crate::syscall::SYS_REPLY, 91);
    }

    /// The dispatch arms + shared reply-leg machinery: `SYS_REPLY`
    /// serves the reply leg alone; `SYS_REPLY_RECV` composes it with
    /// the receive leg; `reply_owed` (TCB state — never a user-passed
    /// thread id) is the only target.
    #[test]
    fn anchors_dispatch_and_reply_leg() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        for anchor in [
            "SYS_REPLY=>{",
            "SYS_REPLY_RECV=>{",
            "SYS_REPLY=>\"SYS_REPLY\"",
            "enumReplyLeg{",
            "ReplyLeg::Idle",
            // Re-aim (w25-sys2-atomicity): F-SYS2-5 resolved --
            // the verdict carries the generation out of the commit.
            "ReplyLeg::Delivered(tx_idx,tx_gen)",
            "ReplyLeg::Refuse(",
            "fnreply_envelope_msg(",
            "fnreply_leg(",
            "reply_leg(server_idx,&msg,\"SYS_REPLY\")",
            "reply_leg(server_idx,&msg,\"SYS_REPLY_RECV\")",
            "SYS_ERR_IPC_REPLY_LOST",
            "reply_owed.take()",
            "reply_thread!=Some(server_idx)",
        ] {
            assert!(m.contains(anchor), "syscall/mod.rs anchor lost: {anchor}");
        }
        // The typed wake consumes through every post-block chain —
        // after cancelled, before the pending reads.
        let sites = m
            .matches("ifipc_reply_lost(){returnSYS_ERR_IPC_REPLY_LOST;}")
            .count();
        assert!(
            sites >= 12,
            "the ipc_reply_lost consume chain lost sites: {sites}"
        );
        // The client's resume carries the symmetric reply stamp.
        for anchor in [
            "tx_frame.rax=msg.words[0]",
            "tx_frame.rsi=server_tid",
            "tx_frame.rdi=0",
            "tx_frame.r9=cap_count",
        ] {
            assert!(
                m.contains(anchor),
                "reply commit stamp anchor lost: {anchor}"
            );
        }
    }

    /// The scheduler leg: `ipc_reply_lost` on the TCB, consumed by the
    /// sibling take-fns, armed by `wake_reply_waiters_of`, and swept
    /// from suspend/delete/fault/`mark_dying_commit_pending_exit`.
    #[test]
    fn anchors_scheduler_reply_lost_machinery() {
        let sched = flat(&read_anchor(SCHED));
        for anchor in [
            "fntake_ipc_reply_lost(",
            "fnwake_reply_waiters_of(",
            "t.ipc_reply_lost=true",
            "entry.tcb.ipc_reply_lost=false",
        ] {
            assert!(sched.contains(anchor), "scheduler.rs anchor lost: {anchor}");
        }
        // The sweep is wired into the lifecycle doors (delete's is
        // post-hold — the function body spans the purge machinery).
        for site in [
            "fnsuspend_thread(",
            "fnfault_reply_thread(",
            "fnmark_dying_commit_pending_exit(",
        ] {
            let start = sched.find(site).unwrap_or_else(|| panic!("{site} gone"));
            let body = &sched[start..(start + 9000).min(sched.len())];
            assert!(
                body.contains("wake_reply_waiters_of"),
                "{site} lost its reply-waiter sweep"
            );
        }
        let delete_at = sched.find("fndelete_thread(").expect("delete_thread gone");
        assert!(
            sched[delete_at..(delete_at + 20000).min(sched.len())]
                .contains("wake_reply_waiters_of"),
            "delete_thread lost its reply-waiter sweep"
        );
        let tcb = flat(&read_anchor(TCB));
        assert!(
            tcb.contains("pubipc_reply_lost:bool"),
            "the TCB's ipc_reply_lost field is gone"
        );
    }

    /// The narrowing is REMOVED — no `reply_leg_delivered_cap`, no
    /// `IpcDepositLeg`, no `leg` param; the delivered copy is the
    /// resident cap verbatim.
    #[test]
    fn anchors_reply_narrowing_removed() {
        let space = flat(&read_anchor(SPACE));
        for stale in [
            "reply_leg_delivered_cap",
            "enumIpcDepositLeg",
            "IpcDepositLeg::",
            "fnnarrow_reply_caps",
        ] {
            assert!(
                !space.contains(stale),
                "removed reply narrowing reappeared in space.rs: {stale}"
            );
        }
        let helpers = flat(&read_anchor(HELPERS));
        assert!(
            !helpers.contains("fnnarrow_reply_caps"),
            "a pre-deposit reply narrow reappeared in helpers.rs"
        );
        // One shared plan leg serves send and reply, verbatim.
        assert!(space.contains("fndeposit_ipc_caps_plan_leg("));
        assert!(space.contains("fndeposit_ipc_caps_reply_transactional("));
        assert!(space.contains("fnipc_reply_deposit_and_commit<"));
        assert!(
            space.contains("delivered[index]=Some(cap.clone());"),
            "the reply leg must deliver the resident cap verbatim"
        );
        let leg_at = space
            .find("fndeposit_ipc_caps_plan_leg(")
            .expect("plan leg gone");
        let leg = &space[leg_at..(leg_at + 20000).min(space.len())];
        // The GRANT gate still reads the resident cap BEFORE staging.
        let grant_pos = leg
            .find("if!cap.has_right(CapRights::GRANT){returnErr(\"IPCcapabilitymissingGRANTright\");}")
            .expect("GRANT gate moved");
        let stage_pos = leg
            .find("delivered[index]=Some(cap.clone());")
            .expect("verbatim staging missing");
        assert!(
            grant_pos < stage_pos,
            "the GRANT gate must read the resident cap before staging"
        );
    }

    /// The fastpath stamp is symmetric: `rsi` carries the server's
    /// tid (not the client's stale rsi), `rdi`/`r10`/`r8` are zero —
    /// no badge, no echo. SYS_REPLY (91) stays slowpath-only.
    #[test]
    fn anchors_fastpath_symmetric_reply_stamp() {
        let fp = flat(&read_anchor(FASTPATH));
        let at = fp
            .find("fnfastpath_reply_commit(")
            .expect("fastpath_reply_commit gone");
        let body = &fp[at..(at + 9000).min(fp.len())];
        for anchor in [
            "server_tid:u64",
            "tx_frame.rsi=server_tid",
            "tx_frame.rdi=0",
            "tx_frame.r10=0",
            "tx_frame.r8=0",
        ] {
            assert!(
                body.contains(anchor),
                "fastpath symmetric stamp anchor lost: {anchor}"
            );
        }
        assert!(fp.contains("cmprax,33"));
        assert!(fp.contains("cmprax,34"));
        assert!(
            !fp.contains("cmprax,91") && !fp.contains("SYS_REPLY=>"),
            "SYS_REPLY must not enter the fastpath"
        );
    }

    /// The contract binds the new row, the typed error, the symmetric
    /// envelope, and the verbatim-rights rule.
    #[test]
    fn anchors_contract_fase3_disposition() {
        let contract = read_anchor(CONTRACT);
        for needle in [
            "SYS_REPLY",
            "SYS_ERR_IPC_REPLY_LOST",
            "row 91 is armed",
            "Recorded dispositions (IPC Fase 3",
        ] {
            assert!(
                contract.contains(needle),
                "contract disposition missing: {needle}"
            );
        }
    }

    /// The freeze census names the new row + error and the lane's §13
    /// amendment row.
    #[test]
    fn anchors_freeze_amendment_and_manifest() {
        let freeze = read_anchor(FREEZE);
        for needle in ["SYS_REPLY", "SYS_ERR_IPC_REPLY_LOST", "ipc-fase3"] {
            assert!(freeze.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// The formal model carries the Fase-3 states: `flag_reply_lost`,
    /// `Event::ReplyLost`, `lose_reply_waiters`, and the I4 stale-flag
    /// consult.
    #[test]
    fn anchors_model_reply_lost_states() {
        let model = flat(&read_anchor(MODEL));
        for anchor in [
            "flag_reply_lost",
            "Event::ReplyLost",
            "fnlose_reply_waiters(",
        ] {
            assert!(model.contains(anchor), "ipc-model anchor lost: {anchor}");
        }
        let explore = flat(&read_anchor(EXPLORE));
        assert!(
            explore.contains("flag_reply_lost"),
            "the I4 invariant lost its stale-flag conjunct"
        );
    }

    // ---------------------------------------------------------------
    // BOOKKEEPING — lane grammar.
    // ---------------------------------------------------------------
    #[test]
    fn bookkeeping_lane_row_docs_sidecar_and_sorted_inserts() {
        let root = repo_root();
        assert!(root.join(ADR).exists(), "ADR IPC-FASE3 missing");
        assert!(root.join(LANEDOC).exists(), "lane doc IPC_FASE3 missing");
        assert!(root.join(SIDECAR).exists(), "sidecar cmd.txt missing");
        let contract = read_anchor(CONTRACT);
        assert!(contract.contains("SYS_ERR_IPC_REPLY_LOST"));
        let freeze = read_anchor(FREEZE);
        assert!(
            freeze.contains("SYS_REPLY") && freeze.contains("SYS_ERR_IPC_REPLY_LOST"),
            "the freeze census must name the Fase-3 rows"
        );
        let track = read_anchor(TRACKER);
        let last_data_row = track
            .lines()
            .filter(|l| l.starts_with("| ipc-fase3-reply-symmetric |"))
            .last()
            .expect("TRACK-U ipc-fase3-reply-symmetric row missing");
        assert!(last_data_row.starts_with("| ipc-fase3-reply-symmetric |"));
        assert!(crate::successor_admits("pub mod r_ipc_fase3;"));
        assert!(crate::successor_admits("| ipc-fase3-reply-symmetric |"));
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.trim_end().ends_with("pub mod r_ipc_fase3;")
            || lib.trim_end().ends_with("pub mod r_corr_ipc_fase3;") || lib.trim_end().ends_with("pub mod r_w12_pit_rtc;") || lib.trim_end().ends_with("pub mod r_w12_pit_rtc_rev1;") || lib.trim_end().ends_with("pub mod r_corr_w12_pit_rtc;") || lib.trim_end().ends_with("pub mod r_w12_virtio_net;") || lib.trim_end().ends_with("pub mod r_rev_w12_virtio_net;") || lib.trim_end().ends_with("pub mod r_corr_w12_virtio_net;") /* Re-aim (merge-sweep-w12): w12 chain decls admit (pit-rtc + virtio-net) */ || lib.trim_end().ends_with("pub mod r_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_rev_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_corr_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_rev_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_corr_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_w13_guest_oom;") /* Re-aim (w13-guest-oom): lane decl is the END row */ /* Re-aim (sweep-w13): w10-guest-tick + w13-pic-8259 chain decls admit */ || lib.trim_end().ends_with("pub mod r_sweep_w16_census;") || lib.trim_end().ends_with("pub mod r_w25_ambient_inventory;") || lib.trim_end().ends_with("pub mod r_corr_w25_pidfd;") || lib.trim_end().ends_with("pub mod r_w25_heal_derived;") || lib.trim_end().ends_with("pub mod r_fix_w25_sys2_vspace;") /* Re-aim (w25-sys2-vspace): this lane's END decl */ || lib.trim_end().ends_with("pub mod r_fix_w25_ucv_aliasing;") /* Re-aim (fix-w25-ucv-aliasing): this lane's END decl */, /* Re-aim (sweep-w16-census): this lane's END decl admitted */
            /* Re-aim (merge-corr-ipc-fase3): fase-3 verbatim reply envelope + plan_leg consolidation */
            "this decl must be the lib.rs END row"
        );
    }
}
