//! Lane 6 Wave-47: reciprocal reply-target pins.
//!
//! Boot evidence (boot47-out4): the registry received a vision
//! OP_LOOKUP, answered NOT_FOUND, and SYS_REPLY_RECV refused
//! with "reply target 8 not waiting for server", ending the
//! naming-server loop. Root cause: the slowpath delivery sites
//! in syscall/mod.rs recorded only server -> client, while
//! SYS_REPLY_RECV revalidation requires client -> server
//! (`reply_target_is(server_identity)`). The arch fastpath
//! already sets both directions; these pins keep every
//! slowpath SYS_CALL delivery site reciprocal.

use crate::source_pins;

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

#[test]
fn wave47_slowpath_call_delivery_sets_reciprocal_reply_target() {
    let src = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    // The revalidation that makes reciprocity load-bearing.
    assert!(src.contains("tcb.reply_target_is(server_identity)"));
    // SYS_RECV popped-sender delivery.
    assert_eq!(
        count(&src, "tcb.set_reply_target(receiver_idx, receiver_generation)"),
        1
    );
    // SYS_CALL rendezvous, both receiver shapes (SYS_RECV pending
    // and SYS_REPLY_RECV frame), after delivery commit.
    assert_eq!(count(&src, "tcb.set_reply_target(rx_idx, rx_gen)"), 2);
    // SYS_REPLY_RECV chained + immediate deliveries name the server.
    assert_eq!(
        count(&src, "tcb.set_reply_target(server_idx, server_generation)"),
        2
    );
    assert!(src.contains("server_idx,\n                                                server_generation,"));
    // Pending-resume deliveries (SYS_RECV + both SYS_REPLY_RECV).
    assert_eq!(
        count(&src, "tcb.set_reply_target(resumed_idx, resumed_generation)"),
        2
    );
    // A rendezvous caller already BlockedOnReceive naming the
    // receiver is a caller awaiting reply, never a plain send
    // to wake.
    assert!(src.contains("tcb.state == ThreadState::BlockedOnReceive"));
    assert!(src.contains("resumed_idx,\n                                    resumed_generation,"));
}

#[test]
fn wave47_vision_lookup_backoff_and_registry_silence() {
    let vision = source_pins::read_anchor("vision_agent/src/main.rs");
    assert!(vision.contains("let mut backoff_yields: u64 = 1;"));
    assert!(vision.contains("backoff_yields = (backoff_yields * 2).min(1024);"));
    let registry = source_pins::read_anchor("registry/src/main.rs");
    // Poll-before-register must not print per request.
    assert!(!registry.contains("print(\"OP_LOOKUP\\n\")"));
    assert!(!registry.contains("print(\"NOT_FOUND\\n\")"));
    assert!(registry.contains("if status != 0 && status != 1 {"));
    assert!(registry.contains("[registry] OP_LOOKUP found"));
    // Service registers/serves before self-benchmarking.
    let llm = source_pins::read_anchor("llm_agent/src/main.rs");
    let register = llm.find("register_with_naming_server();").unwrap();
    let bench = llm.find("run_microtensor_validation();").unwrap();
    assert!(register < bench, "llm registers before validation/bench");
}

#[test]
fn wave47_syscall_wrappers_pin_r15_timeout_zero() {
    // Kernel reads R15 as IPC timeout us (0 = forever); every
    // libveridian syscall asm site must pin it, never garbage.
    let src = source_pins::read_anchor("libveridian/src/syscalls.rs");
    assert_eq!(count(&src, "\"syscall\""), 7);
    assert_eq!(count(&src, "inout(\"r15\") 0u64 => _"), 7);
    // block_current timeout-won purges the queued waiter.
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let block = &sched[sched.find("pub fn block_current").unwrap()
        ..sched.find("pub fn arm_ipc_timeout").unwrap()];
    assert!(block.contains("timeout_idx = Some(cur_idx);"));
    assert!(block.contains("remove_thread_from_ipc_queues(idx)"));
    assert!(!block.contains("let _ = timeout_won;"));
}

#[test]
fn wave47_sys_recv_plain_sender_wake_requires_blocked_on_send() {
    // Boot evidence (boot47-out10): cross-root worker resp2 never
    // arrived; SYS_RECV resumed-pending unblocked pending.sender
    // although its rendezvous SYS_SEND had already returned and
    // it was BlockedOnReceive awaiting the reply.
    // Boot evidence (boot47-out72, Route A ls): the state guard
    // was not enough — the shell's frame-1 rendezvous send had
    // returned and it was BlockedOnSend on frame 2 of the same
    // multi-frame VFS request when the server resumed frame 1
    // and woke it; frame 2 then stranded (server popped a Ready
    // sender and refused, shell blocked on the reply forever).
    // A pending message is installed only by a Delivered send,
    // which already returned: resumed-pending paths must never
    // wake a plain sender. A queued sender is woken only by
    // the Received path that pops it.
    let src = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(
        count(&src, "Plain rendezvous sender: never wake here"),
        3,
        "SYS_RECV + both SYS_REPLY_RECV resumed-pending sites"
    );
    assert!(
        !src.contains("unblock_thread_exact(pending.sender_idx"),
        "no resumed-pending plain-sender wake remains"
    );
}
