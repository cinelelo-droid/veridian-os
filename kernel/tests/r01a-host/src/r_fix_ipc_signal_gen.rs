//! FIX leg -- lane `w25-ipc-signal-gen` (branched off
//! `origin/wave1/integration` tip `8c695e05a`): the static kernel
//! audit ledger (docs/tracku/AUDIT_FINDINGS.md) assigned this lane
//! two P1 wrong-incarnation defects of the deferred-wake class;
//! both close under one discipline: a deferred wake names the
//! (thread_idx, generation) pair captured under the originating
//! hold, and the post-hold write+wake revalidates that pair inside
//! the lock that writes the bits / flips the state.
//!
//!  F-IPC-1 (P1, notification delivery -- `signal_deliver_legs`
//!      cap/space.rs + `signal_and_consume` ipc/notification.rs +
//!      the SYS_SIGNAL arm syscall/mod.rs): the pop/consult ran
//!      under CAP_SPACE but the carried `SignalDelivery` named the
//!      waiter by index alone; the post-lock `with_tcb_mut` +
//!      `unblock_thread` re-read the slot index-only, so a slot
//!      freed by `delete_thread` and reincarnated in the window
//!      inherited the notification bits and the wake on a
//!      DIFFERENT thread. FIX: `SignalConsume` and `SignalDelivery`
//!      carry `generation` alongside `thread_idx` (pop_wait
//!      already captured it; `bound_endpoint_wait` now returns the
//!      consult-validated bound generation), and the door's
//!      write+wake runs through the new
//!      `with_tcb_mut_if_generation` / `unblock_thread_if_generation`
//!      -- a generation mismatch drops the delivery in place (the
//!      word was consumed at pop; it is never resurrected). The
//!      `r01c2_note_notification_signal` probe carries the same
//!      (idx, gen) pair and only counts an accept for a live
//!      incarnation. Sibling doors outside the granted surface --
//!      the IRQ drain (syscall/abi.rs) and the P37 domain-fault
//!      leg (cap/space.rs) -- keep their prior index-only wake by
//!      construction; they carry compile-only `..` pattern binds
//!      and are disclosed in the lane doc as the residual the next
//!      dispatch owns.
//!  F-TCB-DEEP-1 (P1, `wake_reply_waiters_of` + `unblock_thread`,
//!      sched/scheduler.rs): the reply-loss sweep marked
//!      `ipc_reply_lost` under each slot lock but collected the
//!      wake list as bare indices; `unblock_thread` re-read the
//!      slot checking dying+state but never the generation, so a
//!      delete->reincarnate between mark and wake landed the stale
//!      wake on the wrong incarnation. FIX: `woken` carries
//!      `(idx, generation)` pairs and the drain calls
//!      `unblock_thread_if_generation`; the generation check sits
//!      INSIDE the same `THREADS` hold that flips the state to
//!      `Ready` -- a pre-check outside would only move the TOCTOU.
//!      The sibling deferred wake `wake_with_object_destroyed`
//!      (same file, same class) takes the gen-checked door too.
//!      Deferred purge/timeout queues were swept: they already
//!      carry `(blocked_on, ipc_block_seq)` instance discriminators
//!      re-checked under the holds (F-SCH-REV-1-6) -- no index-only
//!      wake survives in the granted surface.
//!
//! Evidence: textual pins on the four production files plus
//! host-fixture behavioral pins driving the real
//! `Notification`/`CapabilitySpace` code and the scheduler host
//! mirrors. kernel/src grant: ipc/notification.rs, cap/space.rs
//! (signal/wait-queue sections), syscall/mod.rs (SYS_SIGNAL block),
//! sched/scheduler.rs (wake_reply_waiters_of + unblock_thread +
//! the thread_idx validation helpers); syscall/abi.rs carries a
//! compile-required `..` pattern bind only. Lane doc
//! `docs/tracku/W25_IPC_SIGNAL_GEN.md`; sidecar
//! `kernel/logs/solo-integration/w25-ipc-signal-gen.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::space::{CapabilitySpace, SignalDelivery};
    use crate::ipc::notification::{Notification, SignalConsume};
    use crate::sched::scheduler::{
        unblock_thread_if_generation, with_tcb_mut_if_generation, TestTcb, ThreadEntry, THREADS,
    };
    use crate::sched::tcb::{BlockedOn, ThreadState};
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_ipc_signal_gen.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `8c695e05a..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "57f90c79f";
    const BASE: &str = "8c695e05a";
    const NOTIF_RS: &str = "kernel/src/ipc/notification.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_IPC_SIGNAL_GEN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-ipc-signal-gen.cmd.txt";
    const MARK: &str = "ipc-signal-gen";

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

    /// Slice a function body by signature needle -> the next
    /// top-level `}` at column 0 (the file's own style).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        nth_fn_body(src, sig, 0)
    }

    /// Slice between two markers -- the flat-text arm idiom the
    /// review pins use (`end_marker` empty -> the next `fn `).
    fn hunk<'a>(src: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("anchor lost: {start_marker}"));
        let rest = &src[start..];
        let end = if end_marker.is_empty() {
            rest[1..].find("fn ").map(|i| i + 1).unwrap_or(rest.len())
        } else {
            // Skip past the start marker itself: an end marker that
            // prefixes it (e.g. `pubfn` inside `pubfnfoo(`) must not
            // match at index 0 and yield an empty slice.
            rest[1..]
                .find(end_marker)
                .map(|i| i + 1)
                .unwrap_or(rest.len())
        };
        &rest[..end]
    }

    fn nth_fn_body<'a>(src: &'a str, sig: &str, n: usize) -> &'a str {
        let mut cursor = 0usize;
        let mut start = None;
        for _ in 0..=n {
            let at = src[cursor..]
                .find(sig)
                .unwrap_or_else(|| panic!("{sig} occurrence {n} missing"));
            start = Some(cursor + at);
            cursor += at + sig.len();
        }
        let start = start.unwrap();
        let tail = &src[start..];
        let end = tail.find("\n}\n").map(|i| i + 3).unwrap_or(tail.len());
        &tail[..end]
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

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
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

    fn install(idx: usize) {
        *THREADS[idx].lock() = Some(ThreadEntry {
            tcb: TestTcb::new(),
        });
    }

    fn reset() {
        for slot in &THREADS {
            *slot.lock() = None;
        }
    }

    fn read<R>(idx: usize, f: impl FnOnce(&TestTcb) -> R) -> R {
        let g = THREADS[idx].lock();
        f(&g.as_ref().expect("installed").tcb)
    }

    fn write(idx: usize, f: impl FnOnce(&mut TestTcb)) {
        let mut g = THREADS[idx].lock();
        f(&mut g.as_mut().expect("installed").tcb);
    }

    // === F-IPC-1: the delivery carries the generation the
    //        pop/consult captured; the door's write+wake
    //        revalidates (idx, generation).

    /// The consume/delivery enums carry generation on every waiter
    /// variant -- `signal_and_consume` fills it from `peer.generation`
    /// (pop-captured under the same hold) and `bound_endpoint_wait`
    /// returns the validated bound generation in its tuple.
    #[test]
    fn f_ipc_1_delivery_carries_generation() {
        let notif = flat(&read_anchor(NOTIF_RS));
        // Both SignalConsume waiter variants declare the field.
        let consume =
            &notif[pos(&notif, "pubenumSignalConsume{")..pos(&notif, "implNotification{")];
        assert_eq!(
            consume.matches("generation:u64").count(),
            2,
            "a SignalConsume waiter lost its generation"
        );
        // pop_wait's capture flows into the QueueWaiter.
        assert!(
            notif.contains("generation:peer.generation"),
            "the queue-pop leg dropped peer.generation"
        );
        // The bound consult returns the validated incarnation.
        assert!(
            notif.contains("pubfnbound_endpoint_wait(&self)->Option<(usize,u64,ObjectHandle)>"),
            "bound_endpoint_wait does not return the generation"
        );
        assert!(
            notif.contains("Some((idx,bound_gen,handle))"),
            "the bound consult dropped its validated generation"
        );
        assert!(
            notif.contains("generation:bound_gen"),
            "the BoundWaiter consume dropped bound_gen"
        );
        // The delivery enum carries it on both variants too.
        let space = flat(&read_anchor(SPACE_RS));
        let delivery = &space[pos(&space, "pub(crate)enumSignalDelivery{")
            ..pos(&space, "pubstructCapabilitySpace{")];
        assert_eq!(
            delivery.matches("generation:u64").count(),
            2,
            "a SignalDelivery waiter lost its generation"
        );
        assert!(
            space.contains("generation:peer.generation"),
            "the deliver legs dropped peer.generation"
        );
        // The re-consult inside the splice leg validates the SAME
        // (idx, gen) pair the consult bound.
        assert!(
            space.contains("hit_idx==idx&&hit_gen==generation&&ep==endpoint"),
            "the re-consult lost the generation conjunct"
        );
    }

    /// The SYS_SIGNAL door revalidates (idx, generation) at the
    /// post-lock write+wake on BOTH waiter arms: the notification-bits
    /// write runs through `with_tcb_mut_if_generation` and the wake
    /// through `unblock_thread_if_generation` -- a stale incarnation
    /// drops the delivery before the bits land.
    #[test]
    fn f_ipc_1_door_revalidates_incarnation() {
        let f = flat(&read_anchor(SYSCALL_MOD_RS));
        let arm = hunk(&f, "SYS_SIGNAL=>{", "SYS_WAIT=>{");
        assert_eq!(
            arm.matches("scheduler::with_tcb_mut_if_generation(")
                .count(),
            2,
            "a SYS_SIGNAL waiter arm lost its gen-checked write"
        );
        assert_eq!(
            arm.matches("scheduler::unblock_thread_if_generation(thread_idx,generation)")
                .count(),
            2,
            "a SYS_SIGNAL waiter arm lost its gen-checked wake"
        );
        // The wake is gated on the write having landed (armed).
        assert_eq!(
            arm.matches("ifarmed.is_some(){").count(),
            2,
            "a SYS_SIGNAL arm unblocks without the armed gate"
        );
        // The queue arm stamps notification_bits inside the
        // gen-checked hold; the bound arm keeps its signal-class set.
        assert!(
            arm.contains("tcb.notification_bits=word;"),
            "the notification-bits write moved"
        );
        assert!(
            arm.contains("tcb.ipc_notified=true;"),
            "the bound arm lost ipc_notified"
        );
        // The r01c2 probe consumes the (idx, gen) pair -- a stale
        // incarnation is never a counted accept.
        assert!(
            arm.contains("Some((thread_idx,generation))"),
            "the r01c2 note dropped the generation pair"
        );
        // The index-only post-hold write+wake shape is gone from the
        // SYS_SIGNAL arm.
        assert!(
            !arm.contains("scheduler::with_tcb_mut(thread_idx,"),
            "an index-only write survives in the SYS_SIGNAL arm"
        );
        assert!(
            !arm.contains("scheduler::unblock_thread(thread_idx);"),
            "an index-only wake survives in the SYS_SIGNAL arm"
        );
        // The probe itself takes the pair and revalidates the
        // incarnation on THREADS.
        let sched = flat(&read_anchor(SCHED_RS));
        assert!(
            sched.contains("fnr01c2_note_notification_signal(waiter:Option<(usize,u64)>)"),
            "the r01c2 note still takes a bare index"
        );
        let probe = hunk(&sched, "pubfnr01c2_note_notification_signal(", "}");
        assert!(
            probe.contains("entry.tcb.generation"),
            "the r01c2 accept lost the incarnation check"
        );
    }

    /// The new scheduler helpers: `with_tcb_mut_if_generation` gates
    /// the write on the live generation; `unblock_thread_inner` runs
    /// the generation check INSIDE the same THREADS hold that flips
    /// the state to Ready -- before the dying gate and the Ready
    /// write, so a recycled slot's stale wake drops in place.
    #[test]
    fn f_ipc_1_gen_checked_helpers_in_lock() {
        let f = flat(&read_anchor(SCHED_RS));
        let with_mut = hunk(&f, "pubfnwith_tcb_mut_if_generation", "pubfn");
        assert!(
            with_mut.contains("ifentry.tcb.generation!=generation{returnNone;}"),
            "the gen-checked TCB access dropped its guard"
        );
        let inner = hunk(&f, "fnunblock_thread_inner(", "pubfn");
        assert!(
            inner.contains("expected_generation:Option<u64>"),
            "unblock_thread_inner lost the expected-generation param"
        );
        let lock_at = pos(&inner, "letmutthread=THREADS[thread_idx].lock();");
        let gen_at = pos(&inner, "ifentry.tcb.generation!=expected_gen");
        let dying_at = pos(&inner, "ifentry.tcb.dying{break;}");
        let ready_at = pos(&inner, "entry.tcb.state=ThreadState::Ready;");
        assert!(
            lock_at < gen_at && gen_at < dying_at && dying_at < ready_at,
            "the generation check escaped the hold's Ready-flip section"
        );
        // The unchecked entry point stays the legacy door; the
        // gen-checked door delegates into the same inner.
        assert!(f.contains("pubfnunblock_thread_if_generation(thread_idx:usize,generation:u64)"));
        let door = hunk(
            &f,
            "pubfnunblock_thread_if_generation(",
            "fnunblock_thread_inner(",
        );
        assert!(
            door.contains("unblock_thread_inner(thread_idx,Some(generation))"),
            "the gen door lost its delegation"
        );
    }

    // === F-TCB-DEEP-1: wake_reply_waiters_of collects
    //        (idx, generation) pairs; the drain calls the
    //        in-lock-validated unblock.

    /// The reply-loss sweep pushes `(idx, t.generation)` captured
    /// inside the slot hold, and the deferred drain calls
    /// `unblock_thread_if_generation` -- no index-only wake survives.
    #[test]
    fn f_tcb_deep_1_woken_carries_generation() {
        let sched = read_anchor(SCHED_RS);
        let body = fn_body(&sched, "pub fn wake_reply_waiters_of(");
        assert!(
            body.contains("heapless::Vec<(usize, u64), MAX_THREADS>"),
            "woken lost the (idx, generation) pair shape"
        );
        assert!(
            body.contains("woken.push((idx, t.generation))"),
            "the capture dropped t.generation"
        );
        assert!(
            body.contains("unblock_thread_if_generation(idx, generation)"),
            "the drain lost the gen-checked unblock"
        );
        assert!(
            !body.contains("unblock_thread(idx)"),
            "an index-only wake survives in wake_reply_waiters_of"
        );
        // The capture site sits inside the per-slot lock loop --
        // the pushed generation is the hold-time incarnation.
        let lock_at = pos(&body, "let mut thread = slot.lock();");
        let push_at = pos(&body, "woken.push((idx, t.generation))");
        let drain_at = pos(&body, "for (idx, generation) in woken");
        assert!(
            lock_at < push_at && push_at < drain_at,
            "the (idx, gen) capture escaped the slot hold"
        );
        // The sibling deferred wake in this surface takes the same
        // door: wake_with_object_destroyed's post-mark unblock is
        // generation-validated too.
        let destroyed = fn_body(&sched, "pub fn wake_with_object_destroyed(");
        assert!(
            destroyed.contains("unblock_thread_if_generation(thread_idx, generation)"),
            "wake_with_object_destroyed kept the index-only wake"
        );
    }

    /// Sweep pin: the timeout/purge deferred wakes stay on their
    /// instance discriminators (blocked_on + ipc_block_seq), not a
    /// bare index -- the F-SCH-REV-1-6 discipline stands and no
    /// index-only deferred wake survives in the granted surface.
    #[test]
    fn f_tcb_deep_1_sweep_queues_carry_instances() {
        let sched = flat(&read_anchor(SCHED_RS));
        // The IPC-timeout collect tuple carries (idx, blocked_on, seq).
        assert!(
            sched.contains(
                "ipc_timeouts[*ipc_timeout_count]=(thread_idx,marked_blocked_on,marked_block_seq);"
            ),
            "the ipc timeout tuple lost the wait-instance capture"
        );
        // The deferred purge entry carries (idx, expected, seq).
        assert!(
            sched.contains("q.deferred_ipc_purge[dlen]=(idx,expected,expected_seq);"),
            "the deferred purge tuple lost the wait-instance capture"
        );
        // And the purge re-validates (blocked_on, ipc_block_seq)
        // under the CAP_SPACE hold before any unlink.
        let space = flat(&read_anchor(SPACE_RS));
        let purge = hunk(&space, "fnpurge_ipc_waiter(", "pubfn");
        assert!(
            purge.contains("expected_seq:u64"),
            "the purge lost its block-instance parameter"
        );
        assert!(
            purge.contains("live!=Some((Some(expected),expected_seq))"),
            "the purge lost its (blocked_on, ipc_block_seq) re-check"
        );
    }

    // === Behavioral: the real Notification code and the host
    //        scheduler mirrors.

    /// signal_and_consume's QueueWaiter carries the generation
    /// pop_wait captured under the hold -- a fixture parked at
    /// generation 7 delivers (idx, 7).
    #[test]
    fn f_ipc_1_pop_capture_delivers_generation() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        write(1, |t| t.generation = 7);
        let mut n = Notification::new();
        assert_eq!(n.wait(0), None);
        assert_eq!(n.wait(1), None);
        assert_eq!(
            n.signal_and_consume(0b11),
            SignalConsume::QueueWaiter {
                thread_idx: 0,
                generation: 0,
                word: 0b11
            }
        );
        assert_eq!(
            n.signal_and_consume(0b100),
            SignalConsume::QueueWaiter {
                thread_idx: 1,
                generation: 7,
                word: 0b100
            }
        );
    }

    /// The bound consult returns (idx, gen, endpoint) and the
    /// BoundWaiter consume carries that validated generation --
    /// a pairing stamped for a recycled incarnation consults None
    /// and falls to the queue leg.
    #[test]
    fn f_ipc_1_bound_consult_carries_generation() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let mut n = Notification::new();
        let notif_handle = ObjectHandle {
            id: 0x51,
            generation: 1,
        };
        let ep_handle = ObjectHandle {
            id: 0x77,
            generation: 1,
        };
        n.set_self_handle(notif_handle);
        write(0, |t| {
            t.generation = 9;
            t.state = ThreadState::BlockedOnReceive;
            t.blocked_on = Some(BlockedOn::Endpoint(ep_handle));
            t.bound_notification = Some(notif_handle);
        });
        n.set_bound_tcb(Some((0, 9)));
        assert_eq!(n.bound_endpoint_wait(), Some((0, 9, ep_handle)));
        assert_eq!(
            n.signal_and_consume(0xA),
            SignalConsume::BoundWaiter {
                thread_idx: 0,
                generation: 9,
                endpoint: ep_handle
            }
        );
        // A pairing stamped for the OLD incarnation consults out:
        // the recycled slot is a different thread.
        let mut n2 = Notification::new();
        n2.set_self_handle(notif_handle);
        n2.set_bound_tcb(Some((0, 4)));
        assert_eq!(n2.bound_endpoint_wait(), None);
    }

    /// The full capability-space delivery carries the generation:
    /// a parked wait-queue waiter pops through
    /// `signal_notification_deliver` as (idx, live gen, badge word).
    #[test]
    fn f_ipc_1_space_delivery_carries_generation() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        crate::cap::cdt::CDT.lock().init(2048);
        install(0);
        write(0, |t| t.generation = 5);
        let mut space = Box::new(CapabilitySpace::new());
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        let notif_id = space
            .test_create_notification(root, 11)
            .expect("create notification");
        space.notification_mut(notif_id).expect("notif").wait(0);
        let mut cap = space.test_slot_cap(root, 11).expect("notification cap");
        cap.badge = 0xB;
        match space.signal_notification_deliver(&cap) {
            Some(SignalDelivery::QueueWaiter {
                thread_idx,
                generation,
                word,
            }) => {
                assert_eq!(thread_idx, 0);
                assert_eq!(generation, 5);
                assert_eq!(word, 0xB);
            }
            other => panic!("a parked waiter must deliver QueueWaiter: {other:?}"),
        }
    }

    /// The drop semantics the door relies on: a recycled slot
    /// (generation moved) refuses the write AND the wake; the same
    /// pair on the live incarnation lands both.
    #[test]
    fn f_ipc_1_recycled_slot_drops_write_and_wake() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        write(0, |t| {
            t.state = ThreadState::BlockedOnNotification;
            t.generation = 3;
        });
        // Stale generation: the write never lands and the wake is
        // dropped in place -- the waiter stays blocked.
        let wrote = with_tcb_mut_if_generation(0, 2, |t| {
            t.notification_bits = 0xFF;
        });
        assert_eq!(wrote, None, "a stale generation admitted the write");
        unblock_thread_if_generation(0, 2);
        assert_eq!(
            read(0, |t| t.notification_bits),
            0,
            "a stale generation delivered notification bits"
        );
        assert_eq!(
            read(0, |t| t.state),
            ThreadState::BlockedOnNotification,
            "a stale generation unblocked the recycled slot"
        );
        // Live incarnation: the pair lands.
        let wrote = with_tcb_mut_if_generation(0, 3, |t| {
            t.notification_bits = 0xFF;
        });
        assert!(wrote.is_some());
        unblock_thread_if_generation(0, 3);
        assert_eq!(read(0, |t| t.notification_bits), 0xFF);
        assert_eq!(read(0, |t| t.state), ThreadState::Ready);
    }

    /// The host mirror of wake_with_object_destroyed keeps the
    /// deferred wake generation-exact end to end.
    #[test]
    fn f_tcb_deep_1_destroy_wake_stays_gen_exact() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        write(0, |t| {
            t.state = ThreadState::BlockedOnReceive;
            t.generation = 4;
        });
        crate::sched::scheduler::wake_with_object_destroyed(0, 7);
        assert!(!read(0, |t| t.ipc_object_destroyed));
        assert_eq!(read(0, |t| t.state), ThreadState::BlockedOnReceive);
        crate::sched::scheduler::wake_with_object_destroyed(0, 4);
        assert!(read(0, |t| t.ipc_object_destroyed));
        assert_eq!(read(0, |t| t.state), ThreadState::Ready);
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs admits, lane
    //        doc + sidecar exist, authored surfaces US-ASCII,
    //        scope guard.

    /// kernel/src bytes are limited to the two findings' surfaces:
    /// notification.rs (SignalConsume + the bound consult triple),
    /// space.rs (SignalDelivery + the deliver legs + a compile-only
    /// `..` bind on the out-of-section P37 leg), syscall/mod.rs
    /// (the SYS_SIGNAL arm), sched/scheduler.rs (the gen-checked
    /// helpers + woken pairs), syscall/abi.rs (a compile-only `..`
    /// bind -- no semantic byte on the IRQ drain leg, residual
    /// disclosed in the lane doc).
    #[test]
    fn fix_scope_defect_sites_only() {
        let base = BASE;
        let mut ksrc = diff_names(base, &["kernel/src"]);
        ksrc.sort();
        // Sorted name order: cap/space < ipc/notification <
        // sched/scheduler < syscall/abi < syscall/mod.
        assert_eq!(
            ksrc,
            vec![
                SPACE_RS.to_string(),
                NOTIF_RS.to_string(),
                SCHED_RS.to_string(),
                SYSCALL_ABI_RS.to_string(),
                SYSCALL_MOD_RS.to_string(),
            ],
            "kernel/src delta beyond the defect sites: {ksrc:?}"
        );
        // Zero production bytes outside kernel/src.
        for dir in ["shared", "libveridian", "init", "pm", "tools", "vmm_smoke"] {
            let names = diff_names(base, &[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        let range = format!("{base}..{LANE_HEAD}");
        for l in git(&["diff", "-U0", range.as_str(), "--", TRACKER]).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| w25-ipc-signal-gen |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces -- the
        // kernel/src defect sites plus the tagged sibling-pin
        // re-aims the new enum field required.
        let declared = [
            SPACE_RS,
            NOTIF_RS,
            SCHED_RS,
            SYSCALL_MOD_RS,
            SYSCALL_ABI_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
            "kernel/tests/r01a-host/src/r20_f20_7.rs",
            "kernel/tests/r01a-host/src/r_ipc_fase0.rs",
            "kernel/tests/r01a-host/src/r_rev_ipc_fase0.rs",
            "kernel/tests/r01a-host/src/r_ipc_fase4.rs",
            "kernel/tests/r01a-host/src/r_corr_ipc_fase4.rs",
        ];
        for f in diff_names(base, &["."]) {
            if f.starts_with("kernel/logs/w25-ipc-signal-gen/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    /// The sibling-pin re-aims are tagged: every QueueWaiter /
    /// BoundWaiter construction or pattern the new field touched
    /// carries its `Re-aim (w25-ipc-signal-gen)` marker.
    #[test]
    fn fix_reaims_carry_the_tag() {
        for (path, needle) in [
            ("kernel/tests/r01a-host/src/r20_f20_7.rs", "QueueWaiter"),
            ("kernel/tests/r01a-host/src/r_ipc_fase0.rs", "QueueWaiter"),
            (
                "kernel/tests/r01a-host/src/r_rev_ipc_fase0.rs",
                "QueueWaiter",
            ),
            ("kernel/tests/r01a-host/src/r_ipc_fase4.rs", "generation"),
            (
                "kernel/tests/r01a-host/src/r_corr_ipc_fase4.rs",
                "generation",
            ),
        ] {
            let src = read_anchor(path);
            assert!(
                src.contains(needle) && src.contains("Re-aim (w25-ipc-signal-gen)"),
                "{path} lost its tagged re-aim"
            );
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
            last_row.starts_with("| w25-ipc-signal-gen |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-ipc-signal-gen");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_ipc_signal_gen;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_ipc_signal_gen;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_ipc_signal_gen\""), "MODS admit");
        assert!(lib.contains("\"| w25-ipc-signal-gen |\""), "ROWS admit");
        // Sorted MODS seat: "r_fabric_hygiene" <
        // "r_fix_ipc_signal_gen" < "r_fix_w25_dma_record".
        let mine = line_idx(&lib, "\"r_fix_ipc_signal_gen\"");
        let prev = line_idx(&lib, "\"r_fabric_hygiene\"");
        let next = line_idx(&lib, "\"r_fix_w25_dma_record\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-iommu2-fixes |" <
        // "| w25-ipc-signal-gen |" < "| w25-ipv6 |".
        let my_row = line_idx(&lib, "\"| w25-ipc-signal-gen |\"");
        let prev_row = line_idx(&lib, "\"| w25-iommu2-fixes |\"");
        let next_row = line_idx(&lib, "\"| w25-ipv6 |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in [
            "F-IPC-1",
            "F-TCB-DEEP-1",
            "unblock_thread_if_generation",
            MARK,
        ] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_ipc_signal_gen") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
