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

use super::klog::{
    klog_read_mode, KlogReadMode, KlogRing, KLOG_FLAGS_KNOWN, KLOG_FLAG_CLEAR, KLOG_FLAG_PEEK,
    KLOG_SIZE,
};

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
// `rsi.min(KLOG_SIZE)`. Hark F-5(c): each chunk is `peek`ed, copied
// out, and only THEN `commit`ted (Consume) — PEEK never commits and
// walks forward by offset. On host the identical protocol runs against
// a Vec standing in for the user range; `fault_after` makes the N-th
// chunk's copy-out fail like an unmapped user page. Returns
// `None` for the arm's `u64::MAX` (fault before any byte moved).
fn sys_klog_read_full(
    ring: &KlogRing,
    user_len: usize,
    user: &mut Vec<u8>,
    consume: bool,
    fault_after: Option<usize>,
) -> Option<usize> {
    let mut total = 0usize;
    let mut remaining = user_len.min(KLOG_SIZE);
    let mut peek_off = 0usize;
    let mut kbuf = [0u8; 512];
    let mut chunks = 0usize;
    let mut err = false;
    while remaining > 0 {
        let want = core::cmp::min(remaining, kbuf.len());
        let (n, start) = ring.peek(peek_off, &mut kbuf[..want]);
        if n == 0 {
            break;
        }
        if fault_after == Some(chunks) {
            err = true;
            break;
        }
        chunks += 1;
        user.extend_from_slice(&kbuf[..n]);
        if consume {
            ring.commit(start, n);
        } else {
            peek_off += n;
        }
        total += n;
        remaining -= n;
    }
    if err && total == 0 {
        return None;
    }
    Some(total)
}

fn sys_klog_read_shape(ring: &KlogRing, user_len: usize, user: &mut Vec<u8>) -> usize {
    sys_klog_read_full(ring, user_len, user, true, None).unwrap()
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
    let arm_end = src[arm_at..]
        .find("crate::syscall::abi::SYS_STALLWATCH =>")
        .expect("SYS_STALLWATCH arm follows SYS_KLOG_READ")
        + arm_at;
    let arm = &src[arm_at..arm_end];
    assert!(
        arm.contains(".min(crate::klog::KLOG_SIZE)"),
        "len must be clamped to ring capacity — an unbounded user len \
         would loop forever on a full ring"
    );
    assert!(
        arm.contains("copy_to_user"),
        "user copyout must go through the checked helper"
    );
    // Hark F-5: the CLEAR bit is decoded by `klog::klog_read_mode`
    // (pinned equal to KLOG_READ_F_CLEAR in abi.rs), so the arm names
    // the decoded mode rather than the raw bit.
    assert!(
        arm.contains("crate::klog::KlogReadMode::Clear"),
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

// ── Hark F-5: peek / commit / strict decode / authority ─────────────

#[test]
fn f5_peek_does_not_advance_cursor() {
    let ring = KlogRing::new();
    for b in b"hello world" {
        ring.push(*b);
    }
    let mut a = [0u8; 5];
    let (n, start) = ring.peek(0, &mut a);
    assert_eq!((n, &a[..]), (5, &b"hello"[..]));
    assert_eq!(start, 0);
    // Offset walks without consuming.
    let mut b = [0u8; 16];
    let (n, start) = ring.peek(6, &mut b);
    assert_eq!(&b[..n], b"world");
    assert_eq!(start, 6);
    // Offset at/after the head yields nothing.
    assert_eq!(ring.peek(11, &mut b).0, 0);
    assert_eq!(ring.peek(usize::MAX, &mut b).0, 0);
    // Everything is still unread.
    let mut all = [0u8; 32];
    assert_eq!(ring.read(&mut all), 11);
    assert_eq!(&all[..11], b"hello world");
}

#[test]
fn f5_commit_is_monotonic_and_never_rewinds() {
    let ring = KlogRing::new();
    for i in 0..100u8 {
        ring.push(i);
    }
    let mut buf = [0u8; 10];
    let (n1, s1) = ring.peek(0, &mut buf);
    // A second consumer peeks the same window and commits first.
    let (n2, s2) = ring.peek(0, &mut buf);
    ring.commit(s2, n2);
    // The stale commit is a no-op (no rewind, no double advance).
    ring.commit(s1, n1);
    let mut rest = [0u8; 200];
    let n = ring.read(&mut rest);
    assert_eq!(n, 90);
    assert_eq!(rest[0], 10);
    // commit of 0 and commit past the write head are no-ops.
    ring.commit(100, 0);
    ring.commit(100, 5);
    ring.push(7);
    assert_eq!(ring.read(&mut rest), 1);
    assert_eq!(rest[0], 7);
}

#[test]
fn f5_commit_after_lap_is_noop() {
    let ring = KlogRing::new();
    for _ in 0..100 {
        ring.push(b'a');
    }
    let mut buf = [0u8; 50];
    let (n, start) = ring.peek(0, &mut buf);
    // Writer laps the whole ring before the commit lands.
    for i in 0..KLOG_SIZE + 10 {
        ring.push((i % 251) as u8);
    }
    ring.commit(start, n);
    let mut sink = vec![0u8; KLOG_SIZE];
    assert_eq!(ring.read(&mut sink), KLOG_SIZE, "newest ringful survives");
    assert_eq!(sink[KLOG_SIZE - 1], ((KLOG_SIZE + 9) % 251) as u8);
}

#[test]
fn f5_copyout_fault_loses_no_bytes() {
    let ring = KlogRing::new();
    for i in 0..2000u32 {
        ring.push((i % 256) as u8);
    }
    // Fault on the very first chunk: arm returns MAX, nothing consumed.
    let mut user = Vec::new();
    assert_eq!(sys_klog_read_full(&ring, 4096, &mut user, true, Some(0)), None);
    assert!(user.is_empty());
    // Fault on the third chunk: two 512 B chunks delivered + committed,
    // partial count returned, the faulted chunk stays unread.
    let mut user = Vec::new();
    assert_eq!(
        sys_klog_read_full(&ring, 4096, &mut user, true, Some(2)),
        Some(1024)
    );
    let mut rest = Vec::new();
    assert_eq!(sys_klog_read_shape(&ring, 4096, &mut rest), 976);
    user.extend(rest);
    assert_eq!(user, (0..2000u32).map(|i| (i % 256) as u8).collect::<Vec<_>>());
}

#[test]
fn f5_peek_mode_reads_everything_and_consumes_nothing() {
    let ring = KlogRing::new();
    for i in 0..1500u32 {
        ring.push((i % 199) as u8);
    }
    let mut a = Vec::new();
    assert_eq!(sys_klog_read_full(&ring, KLOG_SIZE, &mut a, false, None), Some(1500));
    let mut b = Vec::new();
    assert_eq!(sys_klog_read_full(&ring, KLOG_SIZE, &mut b, false, None), Some(1500));
    assert_eq!(a, b, "peek is repeatable");
    let mut c = Vec::new();
    assert_eq!(sys_klog_read_shape(&ring, KLOG_SIZE, &mut c), 1500);
    assert_eq!(a, c, "consume after peek sees the same bytes");
}

#[test]
fn f5_flag_decode_is_strict() {
    assert_eq!(KLOG_FLAG_CLEAR, 1);
    assert_eq!(KLOG_FLAG_PEEK, 2);
    assert_eq!(KLOG_FLAGS_KNOWN, 3);
    assert_eq!(klog_read_mode(0), Some(KlogReadMode::Consume));
    assert_eq!(klog_read_mode(1), Some(KlogReadMode::Clear));
    assert_eq!(klog_read_mode(2), Some(KlogReadMode::Peek));
    assert_eq!(klog_read_mode(3), None, "CLEAR|PEEK is contradictory");
    for bit in 2..64 {
        assert_eq!(klog_read_mode(1u64 << bit), None, "unknown bit {bit}");
        assert_eq!(klog_read_mode((1u64 << bit) | 1), None);
    }
    assert_eq!(klog_read_mode(u64::MAX), None);
}

#[test]
fn f5_only_peek_is_cap_free() {
    assert!(KlogReadMode::Consume.requires_authority());
    assert!(KlogReadMode::Clear.requires_authority());
    assert!(!KlogReadMode::Peek.requires_authority());
}

#[test]
fn f5_dispatch_arm_source_pins() {
    let src = kernel_src("syscall/mod.rs");
    let arm_at = src.find("crate::syscall::abi::SYS_KLOG_READ =>").unwrap();
    let arm_end = src[arm_at..]
        .find("crate::syscall::abi::SYS_STALLWATCH =>")
        .unwrap()
        + arm_at;
    let arm = &src[arm_at..arm_end];
    let decode = arm
        .find("crate::klog::klog_read_mode(frame.rdx)")
        .expect("flags must go through the strict decoder");
    let auth = arm
        .find("lookup_typed_cptr(frame.r10, CapType::Policy, CapRights::READ)")
        .expect("consume/clear must check a Policy READ cap in R10");
    assert!(
        arm[..auth].contains("mode.requires_authority()"),
        "the authority check must be keyed on the decoded mode"
    );
    let drain = arm.find("KLOG.drain()").expect("CLEAR path");
    let peek = arm.find("KLOG.peek(").expect("copy path peeks");
    assert!(decode < auth && auth < drain && auth < peek, "decode, then authorize, then act");
    assert!(!arm.contains("KLOG.read("), "the arm must not use the advance-before-copy read");
    let copy = arm.find("copy_to_user").unwrap();
    let commit = arm.find("KLOG.commit(start, n)").expect("consume commits");
    assert!(copy < commit, "cursor may only advance after a successful copy-out");
    assert!(arm.contains("if err && total == 0"), "partial delivery is reported, not hidden");
}

#[test]
fn f5_abi_flag_mirrors_pinned() {
    for rel in ["syscall/abi.rs", "../../shared/src/syscall_abi.rs"] {
        let abi = kernel_src(rel);
        assert!(abi.contains("pub const KLOG_READ_F_CLEAR: u64 = 1;"), "{rel}");
        assert!(abi.contains("pub const KLOG_READ_F_PEEK: u64 = 2;"), "{rel}");
    }
    let abi = kernel_src("syscall/abi.rs");
    assert!(abi.contains("assert!(KLOG_READ_F_CLEAR == crate::klog::KLOG_FLAG_CLEAR)"));
    assert!(abi.contains("assert!(KLOG_READ_F_PEEK == crate::klog::KLOG_FLAG_PEEK)"));
}

#[test]
fn f5_policy_read_confers_only_log_consume() {
    // The shell holds a READ-only Policy mint. That is safe only while
    // every OTHER Policy-gated verb demands WRITE — pin it.
    let src = kernel_src("syscall/mod.rs");
    let mut reads = 0;
    for (i, _) in src.match_indices("CapType::Policy") {
        let tail = &src[i..core::cmp::min(src.len(), i + 80)];
        if tail.contains("CapRights::READ") {
            reads += 1;
            let before = &src[i.saturating_sub(120)..i];
            assert!(
                before.contains("frame.r10"),
                "only SYS_KLOG_READ's R10 check may accept Policy READ"
            );
        }
    }
    assert_eq!(reads, 1, "exactly one Policy READ gate (SYS_KLOG_READ)");
}

#[test]
fn f5_init_shell_dmesg_passes_log_policy() {
    let init = kernel_src("../../init/src/main.rs");
    // Slot 13, not 12: 12 is SHELL_CSPACE_SPAWN_SLOT. Sharing it made the
    // Phase-6 spawn-endpoint mint fail ("spawn service unavailable").
    assert!(init.contains("const SHELL_CPTR_LOG_POLICY: u64 = 13;"));
    assert!(init.contains("const SHELL_CSPACE_SPAWN_SLOT: u64 = 12;"));
    assert!(
        init.contains("SHELL_CPTR_LOG_POLICY != SHELL_CSPACE_SPAWN_SLOT"),
        "init keeps a const assert that the shell's fixed slots are distinct"
    );
    let mint = init
        .find("SHELL_CPTR_LOG_POLICY,\n        CAP_RIGHT_READ,")
        .or_else(|| init.find("SHELL_CPTR_LOG_POLICY,\r\n        CAP_RIGHT_READ,"))
        .expect("init must mint the shell a READ-only (never WRITE) Policy token");
    assert!(init[mint.saturating_sub(120)..mint].contains("CPTR_POLICY_CAP"));
    let dm = init.find("fn shell_dmesg(").expect("shell_dmesg");
    let body = &init[dm..dm + 4000];
    assert_eq!(
        body.matches("SHELL_CPTR_LOG_POLICY").count(),
        2,
        "both dmesg SYS_KLOG_READ calls (clear + consume) pass the token"
    );
}

#[test]
fn f5_usercopy_pml4_only_under_debug_feature() {
    let src = kernel_src("mm/usercopy.rs");
    for (i, _) in src.match_indices("in PML4 {}") {
        let before = &src[i.saturating_sub(200)..i];
        assert!(
            before.contains("#[cfg(feature = \"usercopy-debug\")]"),
            "page-table physical addresses may only be logged on usercopy-debug builds"
        );
    }
    assert!(src.contains("#[cfg(not(feature = \"usercopy-debug\"))]"));
    let cargo = kernel_src("../Cargo.toml");
    assert!(cargo.contains("\nusercopy-debug = []"), "feature must be declared, never default");
    assert!(!cargo.contains("default = [\"usercopy-debug"));
}
