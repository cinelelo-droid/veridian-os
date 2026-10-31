//! Lane-01 (shell-ux) — kernel log ring (`dmesg` backing store).
//!
//! The production `KlogRing` (kernel/src/klog.rs) is mounted verbatim by
//! this crate root — every test drives the same `push`/`read`/`drain`/
//! `dropped_total` entry points the COM1 mirror hook and the
//! `SYS_KLOG_READ` dispatch run on target; nothing here is a copy.
//!
//! Coverage: FIFO ordering, empty-ring reads, partial reads and cursor
//! advancement, the wrap seam (two-segment copyout), overwrite-oldest
//! with the drop counter, `drain` (`dmesg -c`) semantics, and a host
//! re-enactment of the dispatch chunk loop (the 512 B bounce the
//! syscall arm performs between `KLOG.read` and `copy_to_user`).
//! Source gates then pin the ABI number, the COM1-only mirror guard,
//! and the bounded-copy error contract so a future edit cannot silently
//! renumber the verb or leak COM2 guest traffic into the ring.

use super::klog::{KlogRing, KLOG_SIZE};

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../src/{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

// ── Ring behavior (production code) ─────────────────────────────────

#[test]
fn empty_ring_reads_zero_and_drains_zero() {
    let ring = KlogRing::new();
    let mut buf = [0xAAu8; 64];
    assert_eq!(ring.read(&mut buf), 0, "empty ring must return 0");
    assert_eq!(ring.drain(), 0, "empty ring must drain 0");
    assert_eq!(ring.dropped_total(), 0);
    // Buffer untouched — the ring never writes on an empty read.
    assert!(buf.iter().all(|&b| b == 0xAA));
}

#[test]
fn push_then_read_is_fifo_exact() {
    let ring = KlogRing::new();
    let payload: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
    for &b in &payload {
        ring.push(b);
    }
    let mut out = vec![0u8; payload.len()];
    assert_eq!(ring.read(&mut out), payload.len());
    assert_eq!(out, payload, "ring must preserve byte order exactly");
    // Second read: cursor consumed — nothing left.
    assert_eq!(ring.read(&mut out), 0);
}

#[test]
fn partial_reads_advance_cursor_in_order() {
    let ring = KlogRing::new();
    for i in 0..100u8 {
        ring.push(i);
    }
    let mut collected = Vec::new();
    let mut win = [0u8; 7]; // deliberately non-divisor of 100
    loop {
        let n = ring.read(&mut win);
        if n == 0 {
            break;
        }
        collected.extend_from_slice(&win[..n]);
    }
    assert_eq!(collected.len(), 100);
    assert_eq!(collected, (0..100u8).collect::<Vec<_>>());
}

#[test]
fn wrap_seam_copyout_is_correct() {
    // Fill to within 16 B of the end, consume 32 so the next read
    // straddles the end/beginning seam — exercises the two-segment
    // copy_nonoverlapping path.
    let ring = KlogRing::new();
    for i in 0..KLOG_SIZE - 16 {
        ring.push((i % 256) as u8);
    }
    let mut sink = vec![0u8; KLOG_SIZE];
    assert_eq!(ring.read(&mut sink), KLOG_SIZE - 16);
    // Write 64 more: wraps the write cursor past index 0.
    let tail: Vec<u8> = (0..64u8).map(|i| 0xF0 - i).collect();
    for &b in &tail {
        ring.push(b);
    }
    let mut out = [0u8; 64];
    assert_eq!(ring.read(&mut out), 64);
    assert_eq!(&out[..], &tail[..], "seam-spanning read must reassemble");
    assert_eq!(ring.dropped_total(), 0, "nothing overwritten unread yet");
}

#[test]
fn overwrite_oldest_counts_dropped_and_keeps_newest() {
    let ring = KlogRing::new();
    let over = 100usize;
    for i in 0..KLOG_SIZE + over {
        ring.push((i % 256) as u8);
    }
    // The first `over` bytes were lapped before any read.
    let mut out = vec![0u8; KLOG_SIZE + over];
    let n = ring.read(&mut out);
    assert_eq!(n, KLOG_SIZE, "only one ringful survives unread overrun");
    assert_eq!(ring.dropped_total() as usize, over);
    // Survivors must be the NEWEST KLOG_SIZE bytes, in order.
    let expected: Vec<u8> = (over..KLOG_SIZE + over)
        .map(|i| (i % 256) as u8)
        .collect();
    assert_eq!(&out[..n], &expected[..]);
}

#[test]
fn dropped_accumulates_across_overruns() {
    let ring = KlogRing::new();
    for _ in 0..KLOG_SIZE + 10 {
        ring.push(b'a');
    }
    let mut sink = vec![0u8; KLOG_SIZE];
    assert_eq!(ring.read(&mut sink), KLOG_SIZE);
    assert_eq!(ring.dropped_total(), 10);
    for _ in 0..KLOG_SIZE + 25 {
        ring.push(b'b');
    }
    assert_eq!(ring.read(&mut sink), KLOG_SIZE);
    assert_eq!(ring.dropped_total(), 35, "dropped is cumulative");
}

#[test]
fn drain_reports_discarded_and_leaves_ring_empty() {
    let ring = KlogRing::new();
    for _ in 0..300 {
        ring.push(b'x');
    }
    assert_eq!(ring.drain(), 300, "drain reports bytes skipped");
    let mut buf = [0u8; 16];
    assert_eq!(ring.read(&mut buf), 0, "post-drain read is empty");
    // Drained bytes were *consumed by clear*, not lost to overrun —
    // dropped stays honest (only true overwrites count).
    assert_eq!(ring.dropped_total(), 0);
    for _ in 0..50 {
        ring.push(b'y');
    }
    assert_eq!(ring.drain(), 50);
    assert_eq!(ring.dropped_total(), 0);
}

#[test]
fn drain_after_overrun_counts_lapped_then_discards_rest() {
    let ring = KlogRing::new();
    for _ in 0..KLOG_SIZE + 7 {
        ring.push(b'z');
    }
    // 7 bytes were overwritten unread (dropped); the remaining full
    // ring is then discarded by the clear.
    assert_eq!(ring.drain(), KLOG_SIZE);
    assert_eq!(ring.dropped_total(), 7);
}

#[test]
fn exact_capacity_fill_never_drops() {
    let ring = KlogRing::new();
    for i in 0..KLOG_SIZE {
        ring.push((i % 256) as u8);
    }
    let mut out = vec![0u8; KLOG_SIZE];
    assert_eq!(ring.read(&mut out), KLOG_SIZE);
    assert_eq!(ring.dropped_total(), 0, "full-but-not-lapped loses none");
    let expected: Vec<u8> = (0..KLOG_SIZE).map(|i| (i % 256) as u8).collect();
    assert_eq!(out, expected);
}

#[test]
fn interleaved_producer_consumer_stream() {
    // Mirrors the live pattern: `dmesg` drains while serial_println!
    // keeps appending — each read sees only the delta since the last.
    let ring = KlogRing::new();
    let mut transcript = Vec::new();
    let mut win = [0u8; 13];
    for round in 0..40u8 {
        for i in 0..(round % 5 + 1) {
            ring.push(round.wrapping_mul(31).wrapping_add(i));
        }
        loop {
            let n = ring.read(&mut win);
            if n == 0 {
                break;
            }
            transcript.extend_from_slice(&win[..n]);
        }
    }
    let mut expected = Vec::new();
    for round in 0..40u8 {
        for i in 0..(round % 5 + 1) {
            expected.push(round.wrapping_mul(31).wrapping_add(i));
        }
    }
    assert_eq!(transcript, expected);
    assert_eq!(ring.dropped_total(), 0);
}

// ── Dispatch-shape re-enactment (the SYS_KLOG_READ arm's loop) ──────
//
// kernel/src/syscall/mod.rs: the non-CLEAR path bounces the ring
// through a 512 B kernel buffer into user memory, bounded by
// `rsi.min(KLOG_SIZE)`. On host the identical protocol runs against a
// Vec standing in for the user range — the point is the *shape*
// (bounded chunks until the ring is empty), not the copy primitive.
fn sys_klog_read_shape(ring: &KlogRing, user_len: usize, user: &mut Vec<u8>) -> usize {
    let mut total = 0usize;
    let mut remaining = user_len.min(KLOG_SIZE);
    let mut kbuf = [0u8; 512];
    while remaining > 0 {
        let want = core::cmp::min(remaining, kbuf.len());
        let n = ring.read(&mut kbuf[..want]);
        if n == 0 {
            break;
        }
        user.extend_from_slice(&kbuf[..n]);
        total += n;
        remaining -= n;
    }
    total
}

#[test]
fn syscall_shape_bounded_by_request_and_ring() {
    let ring = KlogRing::new();
    for i in 0..5000u32 {
        ring.push((i % 256) as u8);
    }
    // Request smaller than ring content: exactly `request` bytes move.
    let mut user = Vec::new();
    assert_eq!(sys_klog_read_shape(&ring, 1200, &mut user), 1200);
    assert_eq!(user.len(), 1200);
    // Request larger than remaining: only the delta moves.
    let mut user2 = Vec::new();
    assert_eq!(sys_klog_read_shape(&ring, KLOG_SIZE, &mut user2), 3800);
    assert_eq!(user2.len(), 3800);
    // Fidelity: concatenation reproduces the byte stream in order.
    user.extend(user2);
    assert_eq!(
        user,
        (0..5000u32).map(|i| (i % 256) as u8).collect::<Vec<_>>()
    );
    // Empty ring: 0.
    let mut user3 = Vec::new();
    assert_eq!(sys_klog_read_shape(&ring, 512, &mut user3), 0);
}

#[test]
fn syscall_shape_request_clamped_to_ring_size() {
    // rsi > KLOG_SIZE must not over-read: the arm's `.min(KLOG_SIZE)`
    // bound is the contract under test (a >64 KiB user buffer cannot
    // pull bytes that were never written).
    let ring = KlogRing::new();
    for _ in 0..100 {
        ring.push(b'!');
    }
    let mut user = Vec::new();
    let moved = sys_klog_read_shape(&ring, usize::MAX, &mut user);
    assert_eq!(moved, 100);
    assert_eq!(user.len(), 100);
}

// ── Source gates (unmountable surfaces pinned on the real files) ────

#[test]
fn abi_number_is_72_past_lane_owned_70_71() {
    let abi = kernel_src("syscall/abi.rs");
    assert!(
        abi.contains("pub const SYS_KLOG_READ: u64 = 72;"),
        "SYS_KLOG_READ must stay at 72 — 70/71 are integration-owned \
         (SYS_VSPACE_DESTROY / SYS_TCB_STATE); renumbering a published \
         syscall breaks every caller"
    );
    assert!(
        abi.contains("pub const KLOG_READ_F_CLEAR: u64 = 1;"),
        "KLOG_READ_F_CLEAR flag must stay at bit0"
    );
    // The shared (userspace-visible) twin must carry the same number —
    // libveridian's klog_read syscall()s whatever it declares.
    let shared = kernel_src("../../shared/src/syscall_abi.rs");
    assert!(
        shared.contains("pub const SYS_KLOG_READ: u64 = 72;"),
        "shared ABI twin must declare the same syscall number"
    );
}

#[test]
fn dispatch_arm_is_bounded_and_fail_closed() {
    let src = kernel_src("syscall/mod.rs");
    let arm_at = src
        .find("crate::syscall::abi::SYS_KLOG_READ =>")
        .expect("dispatch must carry a SYS_KLOG_READ arm");
    let arm = &src[arm_at..arm_at + 4000];
    assert!(
        arm.contains(".min(crate::klog::KLOG_SIZE)"),
        "len must be clamped to ring capacity — an unbounded user len \
         would loop forever on a full ring"
    );
    assert!(
        arm.contains("copy_to_user"),
        "user copyout must go through the checked helper"
    );
    assert!(
        arm.contains("KLOG_READ_F_CLEAR"),
        "CLEAR flag path (dmesg -c) must exist"
    );
    assert!(
        arm.contains("return u64::MAX"),
        "bad user range must fail closed"
    );
    // Return encoding: dropped in high 32, moved in low 32 — the caller
    // can always tell evidence was truncated.
    assert!(
        arm.contains("dropped_total() << 32"),
        "return must pack the cumulative drop counter"
    );
}

#[test]
fn com1_only_mirror_guard_pins() {
    // SERIAL2 (COM2) is the lane-04 guest transport: raw ttyS1 bytes
    // must never enter the kernel log ring — they would flood it and
    // leak guest-console content into a kernel surface. The push site
    // inside write_byte must stay behind the port guard.
    let src = kernel_src("serial.rs");
    let push_at = src
        .find("crate::klog::KLOG.push(byte)")
        .expect("write_byte must mirror into crate::klog::KLOG");
    let before = &src[..push_at];
    let guard_at = before
        .rfind("if self.base == COM1_PORT")
        .expect("KLOG.push must be gated on COM1_PORT");
    assert!(
        push_at - guard_at < 200,
        "the COM1_PORT guard must immediately enclose the push"
    );
    // And the ring capacity stays the documented 64 KiB power of two.
    let klog = kernel_src("klog.rs");
    assert!(
        klog.contains("pub const KLOG_SIZE: usize = 1 << 16;"),
        "KLOG_SIZE must remain the 64 KiB power-of-two ring"
    );
}
