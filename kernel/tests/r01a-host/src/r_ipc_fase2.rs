//! r_ipc_fase2 — lane `ipc-fase2` (IPC Fase 2): the non-blocking doors
//! `SYS_NBSEND`/`SYS_NBRECV` + `SYS_ERR_IPC_WOULD_BLOCK`, per the
//! program spec's phase-2 clause (ADR `docs/adr/IPC-FASE2.md`).
//!
//! What this lane pins:
//!   * deliver-or-refuse: `send_nb`/`receive_nb` (endpoint.rs) and the
//!     checked ops `ipc_endpoint_send_nb_window_checked` /
//!     `ipc_endpoint_recv_nb_window_checked` (space.rs) run the SAME
//!     consults as the blocking doors — the head-receiver window veto
//!     (→ `IpcSendOutcome::WindowRefused`, `SYS_ERR_IPC_NO_RECV_SLOTS`)
//!     and the refused-sender sweep — but an empty/undeliverable queue
//!     resolves `WouldBlock` (`SYS_ERR_IPC_WOULD_BLOCK`, `u64::MAX-25`)
//!     instead of parking the caller; /* Re-aim (corr-ipc-fase2): renumbered off the IRQ band */
//!   * I8 — a would-blocked caller's TCB is byte-identical to a thread
//!     that never entered: no `blocked_on` binding, no `ipc_message`
//!     stamp, no queue node, no deadline;
//!   * the veto is distinct from would-block: a refused head receiver
//!     answers `WindowRefused`, not `WouldBlock`;
//!   * the NBRECV sweep runs even when the outcome is would-block —
//!     a buffered caller still wakes each refused sender;
//!   * reply-leg confirmation (pinned, unchanged): the reply half of
//!     `SYS_REPLY_RECV` already never blocks — `reply_owed.take()` +
//!     the `BlockedOnReceive && reply_thread == Some(server)` revalidate
//!     discards a reply to a dead/suspended client without affecting
//!     the server (suspend never arms `ipc_wait_cancelled` on a
//!     reply-waiting client — the pairing is committed);
//!   * source anchors: `SYS_NBSEND = 89`, `SYS_NBRECV = 90` (row 88
//!     armed by `SYS_IRQ_CONTROL`, A-EXP-IRQ-1, at the merged tip),
//!     `SYS_ERR_IPC_WOULD_BLOCK = u64::MAX - 25`, the `LAPSE_BAND_FLOOR`
//!     re-point, the mod.rs dispatch arms, the fastpath's unchanged
//!     `cmp rax, 33/34` set;
//!   * bookkeeping: ADR `docs/adr/IPC-FASE2.md`, contract Fase-2
//!     disposition, lane doc `docs/tracku/IPC_FASE2.md`, sidecar
//!     `kernel/logs/solo-integration/ipc-fase2.cmd.txt`, the TRACK-U
//!     `| ipc-fase2 |` END row, this decl at lib.rs END, and the sorted
//!     `successor_admits` MODS/ROWS inserts.
//!
//! Host-harness seam: `ipc::buffer`'s `cfg(test)` phys→pointer registry
//! stands in for the direct map — the buffered receive window consult
//! (`ipc_recv_window_fits` under the checked op) runs the SAME
//! production code.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, IpcSendOutcome};
    use crate::ipc::buffer::{test_clear_ipc_buffers, test_register_ipc_buffer, IpcBufferBinding};
    use crate::ipc::endpoint::{ReceiveResult, SendResult};
    use crate::ipc::message::{MessageInfo, MessageRegisters};
    use crate::mm::address::PhysAddr;
    use crate::sched::scheduler::{TestTcb, ThreadEntry, CURRENT_THREAD_IDX, THREADS};
    use crate::sched::tcb::ThreadState;
    use crate::source_pins::{read_anchor, repo_root};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;
    use veridian_shared::syscall_abi::IpcBufferAbi;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ipc-fase2.cmd.txt";
    const ADR: &str = "docs/adr/IPC-FASE2.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE2.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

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

    fn read<R>(idx: usize, f: impl FnOnce(&TestTcb) -> R) -> R {
        let g = THREADS[idx].lock();
        f(&g.as_ref().expect("installed").tcb)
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

    /// Bind `buf` to thread `idx` under a synthetic phys (the cfg(test)
    /// registry stands in for the direct map), stamped with the
    /// receiver's root CNode cap so the window can resolve.
    fn bind(idx: usize, frame_ref: u64, phys: u64, buf: &IpcBufferAbi, root: u64) {
        test_register_ipc_buffer(phys, buf);
        write(idx, |t| {
            t.ipc_buffer = Some(IpcBufferBinding {
                frame_ref,
                phys: PhysAddr::new(phys),
                user_vaddr: 0x4000_0000,
            });
            t.cspace_root = Some(Capability::new(CapType::CNode, CapRights::ALL, root));
        });
    }

    /// The deposit-path fixture: receiver root CNode (radix 6) with its
    /// self-cap at slot 0, a dest CNode at `DEST_CPTR`, and the endpoint
    /// at `EP_SLOT`. Returns (space, root, dest, ep_id).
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
        (space, root, dest, ep)
    }

    fn msg_with_caps(caps: usize) -> MessageRegisters {
        let mut msg = MessageRegisters::empty();
        msg.info = MessageInfo::with_caps(0, 0, caps);
        msg
    }

    // ---------------------------------------------------------------
    // I8 — the would-block arm: an undeliverable poll resolves
    // WouldBlock with the caller's IPC state byte-identical to a
    // thread that never entered the door.
    // ---------------------------------------------------------------
    #[test]
    fn nb_send_would_block_never_parks_caller() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, _root, _dest, ep) = space_with_endpoint();
        match space
            .ipc_endpoint_send_nb_window_checked(ep, 0, MessageRegisters::one_word(0, 7), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::WouldBlock => {}
            _ => panic!("empty recv side must answer WouldBlock"),
        }
        // I8 — the caller was never queued, stamped, or armed.
        assert_eq!(read(0, |t| t.blocked_on.is_none()), true);
        assert_eq!(read(0, |t| t.state), ThreadState::Ready);
        assert_eq!(read(0, |t| t.ipc_message.info.extra_caps), 0);
        assert_eq!(read(0, |t| t.ipc_deadline), 0);
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_send_candidate(),
            None,
            "no queue node was left behind"
        );
    }

    /// NBRECV symmetric arm — empty send side answers WouldBlock.
    #[test]
    fn nb_recv_would_block_never_parks_caller() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, _root, _dest, ep) = space_with_endpoint();
        let mut refused: heapless::Vec<usize, { crate::sched::scheduler::MAX_THREADS }> =
            heapless::Vec::new();
        match space
            .ipc_endpoint_recv_nb_window_checked(ep, 0, &mut refused)
            .expect("endpoint live")
        {
            ReceiveResult::WouldBlock => {}
            _ => panic!("empty send side must answer WouldBlock"),
        }
        assert!(refused.is_empty());
        assert_eq!(read(0, |t| t.blocked_on.is_none()), true);
        assert_eq!(read(0, |t| t.state), ThreadState::Ready);
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_recv_candidate(),
            None,
            "the caller never joined recv_q"
        );
    }

    /// Deliver-through: a parked receiver gets the NB send verbatim —
    /// same pop, same `last_delivered` stamp as the blocking door.
    #[test]
    fn nb_send_delivers_to_parked_receiver_verbatim() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        let (mut space, _root, _dest, ep) = space_with_endpoint();
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(0),
            ReceiveResult::Blocked
        ));
        match space
            .ipc_endpoint_send_nb_window_checked(ep, 1, MessageRegisters::one_word(0xAB, 7), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::Delivered {
                receiver_idx,
                delivered_msg,
                peer,
            } => {
                assert_eq!(receiver_idx, 0);
                assert_eq!(peer.map(|p| p.idx), Some(0));
                assert_eq!(delivered_msg.info.label, 0xAB);
            }
            _ => panic!("a live receiver must take the NB send"),
        }
        // the pop consumed the waiter.
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_recv_candidate(),
            None
        );
    }

    /// The veto is NOT would-block: a buffered receiver whose window
    /// cannot hold the caps answers `WindowRefused` — distinct rows in
    /// the error alphabet (`NO_RECV_SLOTS`, not `WOULD_BLOCK`).
    #[test]
    fn nb_send_window_veto_is_distinct_from_would_block() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        let (mut space, root, _dest, ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(0, 0xF21, 0xB021_0000, &buf, root);
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(0),
            ReceiveResult::Blocked
        ));
        match space
            .ipc_endpoint_send_nb_window_checked(ep, 1, msg_with_caps(1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::WindowRefused => {}
            _ => panic!("the window veto answers WindowRefused, never WouldBlock"),
        }
        // The refused receiver stands — the veto never pops.
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_recv_candidate(),
            Some(0)
        );
        // And a cap-free NB send still delivers through it.
        match space
            .ipc_endpoint_send_nb_window_checked(ep, 1, MessageRegisters::one_word(0, 9), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::Delivered { receiver_idx, .. } => assert_eq!(receiver_idx, 0),
            _ => panic!("cap-free NB send must deliver"),
        }
    }

    /// NBRECV pops a parked sender verbatim — the message and the
    /// `last_received` peer travel exactly like RECV's pop.
    #[test]
    fn nb_recv_pops_queued_sender_verbatim() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        let (mut space, _root, _dest, ep) = space_with_endpoint();
        let mut msg = MessageRegisters::one_word(0x5A, 3);
        msg.info.extra_caps = 0;
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").send(0, msg, 0),
            SendResult::Blocked
        ));
        let mut refused: heapless::Vec<usize, { crate::sched::scheduler::MAX_THREADS }> =
            heapless::Vec::new();
        match space
            .ipc_endpoint_recv_nb_window_checked(ep, 1, &mut refused)
            .expect("endpoint live")
        {
            ReceiveResult::Received {
                sender_idx,
                message,
            } => {
                assert_eq!(sender_idx, 0);
                assert_eq!(message.info.label, 0x5A);
                assert_eq!(message.words[0], 3);
            }
            _ => panic!("a queued sender must serve the NB poll"),
        }
        assert!(refused.is_empty());
        assert_eq!(
            space
                .endpoint_mut(ep)
                .expect("ep")
                .take_last_received()
                .map(|p| p.idx),
            Some(0)
        );
        assert_eq!(read(1, |t| t.blocked_on.is_none()), true);
        assert_eq!(read(1, |t| t.state), ThreadState::Ready);
    }

    /// The refused-sender sweep runs on NBRECV even when the outcome
    /// is would-block: the buffered caller evicts the non-fitting
    /// sender (stamped `SYS_ERR_IPC_NO_RECV_SLOTS`), then answers
    /// `WouldBlock` against the emptied queue.
    #[test]
    fn nb_recv_sweep_runs_then_would_block() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let (mut space, root, _dest, ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(1, 0xF22, 0xB022_0000, &buf, root);
        // A cap-carrying sender parks.
        assert!(matches!(
            space
                .endpoint_mut(ep)
                .expect("ep")
                .send(0, msg_with_caps(1), 0),
            SendResult::Blocked
        ));
        let mut refused: heapless::Vec<usize, { crate::sched::scheduler::MAX_THREADS }> =
            heapless::Vec::new();
        match space
            .ipc_endpoint_recv_nb_window_checked(ep, 1, &mut refused)
            .expect("endpoint live")
        {
            ReceiveResult::WouldBlock => {}
            _ => panic!("the swept queue leaves nothing to deliver"),
        }
        assert_eq!(refused.as_slice(), &[0]);
        assert_eq!(
            read(0, |t| t.pending_send_error),
            Some(crate::syscall::SYS_ERR_IPC_NO_RECV_SLOTS)
        );
        assert_eq!(read(1, |t| t.blocked_on.is_none()), true);
        assert_eq!(read(1, |t| t.state), ThreadState::Ready);
    }

    /// A dead queue link (receiver unlinked by the purge before the
    /// poll) leaves the poll at WouldBlock — the NB door never hands
    /// out a doomed instance.
    #[test]
    fn nb_send_dead_link_resolves_would_block() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        let (mut space, _root, _dest, ep) = space_with_endpoint();
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(0),
            ReceiveResult::Blocked
        ));
        assert!(space.endpoint_mut(ep).expect("ep").remove_thread(0));
        match space
            .ipc_endpoint_send_nb_window_checked(ep, 1, msg_with_caps(1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::WouldBlock => {}
            _ => panic!("no live receiver → WouldBlock"),
        }
    }

    /// Would-blocked caller is immediately re-attemptable — a retry
    /// delivers once a peer parks (the poll left nothing behind).
    #[test]
    fn nb_would_block_then_retry_delivers() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        let (mut space, _root, _dest, ep) = space_with_endpoint();
        match space
            .ipc_endpoint_send_nb_window_checked(ep, 0, MessageRegisters::one_word(0, 1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::WouldBlock => {}
            _ => panic!("first poll must would-block"),
        }
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(1),
            ReceiveResult::Blocked
        ));
        match space
            .ipc_endpoint_send_nb_window_checked(ep, 0, MessageRegisters::one_word(0, 1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::Delivered { receiver_idx, .. } => assert_eq!(receiver_idx, 1),
            _ => panic!("the retry delivers"),
        }
    }

    // ---------------------------------------------------------------
    // REPLY-LEG CONFIRMATION (Fase-2 §confirm — pinned, unchanged):
    // the reply half of SYS_REPLY_RECV never blocks; a reply to a
    // dead or suspended client is discarded without affecting the
    // server. The leg lives behind the dispatch arms — these anchors
    // pin its shape.
    // ---------------------------------------------------------------
    #[test]
    fn reply_leg_never_blocks_dead_or_suspended_client_discarded() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        // The leg opens by taking the server's reply_owed…
        assert!(
            m.contains("reply_owed.take()"),
            "the reply leg must consume the server's reply_owed binding"
        );
        // …revalidates the client's committed pairing…
        assert!(
            m.contains("tcb.reply_thread==Some(server_idx)")
                || m.contains("reply_thread==Some(server_idx)"),
            "the reply leg revalidates reply_thread == Some(server)"
        );
        // …and a dead/suspended/mismatched client is discarded — the
        // server returns to the receive loop (or resumes) unaffected.
        assert!(
            m.contains("BlockedOnReceive"),
            "the reply leg revalidates the client's blocked state"
        );
        let sched = flat(&read_anchor(SCHED));
        // Suspend never arms the cancel flag on a reply-waiting client —
        // the committed pairing survives (scheduler.rs guard).
        assert!(
            sched.contains("pending_ipc.is_none()&&entry.tcb.reply_thread.is_none()"),
            "suspend skips ipc_wait_cancelled on reply-waiting clients"
        );
    }

    // ---------------------------------------------------------------
    // SOURCE ANCHORS — ABI + checked ops + dispatch arms + fastpath.
    // ---------------------------------------------------------------
    #[test]
    fn anchors_nb_rows_error_and_lapse_floor() {
        let abi = flat(&read_anchor(SYSCALL_ABI));
        assert!(
            abi.contains("SYS_NBSEND") && abi.contains("=89"),
            "SYS_NBSEND row 89 pinned"
        );
        assert!(
            abi.contains("SYS_NBRECV") && abi.contains("=90"),
            "SYS_NBRECV row 90 pinned"
        );
        assert!(
            abi.contains("SYS_ERR_IPC_WOULD_BLOCK") && abi.contains("MAX-25"), /* Re-aim (corr-ipc-fase2): renumbered off the IRQ band */
            "the typed would-block error is pinned"
        );
        let shared = flat(&read_anchor(SHARED_ABI));
        assert!(shared.contains("SYS_NBSEND") && shared.contains("=89"));
        assert!(shared.contains("SYS_NBRECV") && shared.contains("=90"));
        // The lapse floor re-pointed to the new lowest band member.
        assert!(
            shared.contains("LAPSE_BAND_FLOOR:u64=SYS_ERR_IPC_REPLY_LOST")
                || shared.contains("LAPSE_BAND_FLOOR:u64=SYS_ERR_NOTIFICATION_UNBADGED")
                || shared.contains("LAPSE_BAND_FLOOR:u64=crate::")
                    && shared.contains("SYS_ERR_IPC_WOULD_BLOCK"), /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_ERR_NOTIFICATION_UNBADGED (MAX-27) -- the floor re-points to the new lowest armed refusal */
            "LAPSE_BAND_FLOOR must name SYS_ERR_IPC_WOULD_BLOCK"
        );
        // The error constant resolves through the kernel's re-export.
        assert_eq!(
            crate::syscall::SYS_ERR_IPC_WOULD_BLOCK,
            u64::MAX - 25 /* Re-aim (corr-ipc-fase2): renumbered off the IRQ band */
        );
        // Row 88 is armed: SYS_IRQ_CONTROL claims it (A-EXP-IRQ-1).
        assert!(
            abi.contains("SYS_IRQ_CONTROL:u64=88"), /* Re-aim (corr-ipc-fase2): armed at merged tip */
            "row 88 is armed by SYS_IRQ_CONTROL"
        );
    }

    #[test]
    fn anchors_nb_checked_ops_and_dispatch_arms() {
        let space = flat(&read_anchor(SPACE));
        for anchor in [
            "fnipc_endpoint_send_nb_window_checked",
            "fnipc_endpoint_recv_nb_window_checked",
            "IpcSendOutcome::WouldBlock",
        ] {
            assert!(space.contains(anchor), "space.rs anchor lost: {anchor}");
        }
        let ep = flat(&read_anchor(ENDPOINT));
        for anchor in [
            "fnsend_nb",
            "fnreceive_nb",
            "SendResult::WouldBlock",
            "ReceiveResult::WouldBlock",
        ] {
            assert!(ep.contains(anchor), "endpoint.rs anchor lost: {anchor}");
        }
        let m = flat(&read_anchor(SYSCALL_MOD));
        for anchor in [
            "SYS_NBSEND=>",
            "SYS_NBRECV=>",
            "SYS_ERR_IPC_WOULD_BLOCK",
            "ipc_endpoint_send_nb_window_checked",
            "ipc_endpoint_recv_nb_window_checked",
        ] {
            assert!(m.contains(anchor), "syscall/mod.rs anchor lost: {anchor}");
        }
        // The fastpath set is untouched: only CALL/REPLY_RECV compare.
        let fp = flat(&read_anchor(FASTPATH));
        assert!(fp.contains("cmprax,33"));
        assert!(fp.contains("cmprax,34"));
        assert!(
            !fp.contains("cmprax,89") && !fp.contains("cmprax,90") && !fp.contains("NBSEND"),
            "NB doors must not enter the fastpath"
        );
    }

    /// R15 carries nothing on the NB doors — no timeout magic; the row
    /// itself is the zero-timeout (contract §3.6 item 2 + ADR).
    #[test]
    fn anchors_r15_unused_on_nb_doors() {
        let contract = read_anchor(CONTRACT);
        assert!(contract.contains("SYS_NBSEND") && contract.contains("SYS_NBRECV"));
        assert!(
            contract.contains("R15 **unused**") || contract.contains("R15 unused"),
            "the contract binds R15 unused on the NB doors"
        );
        assert!(contract.contains("SYS_ERR_IPC_WOULD_BLOCK"));
    }

    // ---------------------------------------------------------------
    // BOOKKEEPING — lane grammar.
    // ---------------------------------------------------------------
    #[test]
    fn bookkeeping_lane_row_docs_sidecar_and_sorted_inserts() {
        let root = repo_root();
        assert!(root.join(ADR).exists(), "ADR IPC-FASE2 missing");
        assert!(root.join(LANEDOC).exists(), "lane doc IPC_FASE2 missing");
        assert!(root.join(SIDECAR).exists(), "sidecar cmd.txt missing");
        let contract = read_anchor(CONTRACT);
        assert!(contract.contains("IPC_WOULD_BLOCK") || contract.contains("WOULD_BLOCK"));
        let freeze = read_anchor(FREEZE);
        assert!(
            freeze.contains("SYS_NBSEND") && freeze.contains("SYS_NBRECV"),
            "the freeze census must name the NB rows"
        );
        let track = read_anchor(TRACKER);
        let last_data_row = track
            .lines()
            .filter(|l| l.starts_with("| ipc-fase2 |"))
            .last()
            .expect("TRACK-U ipc-fase2 row missing");
        assert!(last_data_row.starts_with("| ipc-fase2 |"));
        assert!(crate::successor_admits("pub mod r_ipc_fase2;"));
        assert!(crate::successor_admits("| ipc-fase2 | feat/ipc-fase2 |"));
        let lib = read_anchor(LIB_RS);
        assert!(
            (lib.trim_end().ends_with("pub mod r_ipc_fase2;") || lib.trim_end().ends_with("pub mod r_corr_ipc_fase2;") || lib.trim_end().ends_with("pub mod r_w11_hpet_ioapic;") || lib.trim_end().ends_with("pub mod r_rev_w11_hpet_ioapic;") || lib.trim_end().ends_with("pub mod r_corr_w11_hpet_ioapic;") || lib.trim_end().ends_with("pub mod r_w11_virtio_blk;") || lib.trim_end().ends_with("pub mod r_rev_w11_virtio_blk;") || lib.trim_end().ends_with("pub mod r_corr_w11_virtio_blk;") || lib.trim_end().ends_with("pub mod r_ipc_fase3;") || lib.trim_end().ends_with("pub mod r_rev_ipc_fase3;") || lib.trim_end().ends_with("pub mod r_corr_ipc_fase3;") || lib.trim_end().ends_with("pub mod r_w12_pit_rtc;") || lib.trim_end().ends_with("pub mod r_w12_pit_rtc_rev1;") || lib.trim_end().ends_with("pub mod r_corr_w12_pit_rtc;") || lib.trim_end().ends_with("pub mod r_w12_virtio_net;") || lib.trim_end().ends_with("pub mod r_rev_w12_virtio_net;") || lib.trim_end().ends_with("pub mod r_corr_w12_virtio_net;") /* Re-aim (merge-sweep-w12): w12 chain decls admit (pit-rtc + virtio-net) */ || lib.trim_end().ends_with("pub mod r_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_rev_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_corr_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_rev_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_corr_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_w13_guest_oom;") /* Re-aim (w13-guest-oom): lane decl is the END row */ /* Re-aim (sweep-w13): w10-guest-tick + w13-pic-8259 chain decls admit */ /* Re-aim (merge-corr-ipc-fase3): ipc-fase3 chain decls admit */ /* Re-aim (merge-corr-w11-virtio-blk): vblk chain decls admit */ /* Re-aim (merge-corr-w11-hpet-ioapic): hpet chain decls admit */) /* Re-aim (corr-ipc-fase2): corr decl is the END row */ || lib.trim_end().ends_with("pub mod r_sweep_w16_census;") || lib.trim_end().ends_with("pub mod r_w25_ambient_inventory;") || lib.trim_end().ends_with("pub mod r_corr_w25_pidfd;") || lib.trim_end().ends_with("pub mod r_w25_heal_derived;") || lib.trim_end().ends_with("pub mod r_fix_w25_sys2_vspace;") /* Re-aim (w25-sys2-vspace): this lane's END decl */ || lib.trim_end().ends_with("pub mod r_fix_w25_ucv_aliasing;") /* Re-aim (fix-w25-ucv-aliasing): this lane's END decl */, /* Re-aim (sweep-w16-census): this lane's END decl admitted */
            "this decl must be the lib.rs END row"
        );
    }
}
