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
