//! Lane 8 Wave-33 (fresh verification of base 75d735801):
//! adversarial pins for five items. (1) WordFrameQueue mirror:
//! generated send and recv sequences checked against an
//! independent model (refused sends queue nothing and move no
//! counter, WouldBlock leaves counters and output untouched,
//! round_trip restores depth), plus a guard-text census tying
//! the host exact-8 send guard to the guest runtime guard.
//! (2) TCB precedence recount: independent first-index search
//! placing TCB, overflow, mapped, range, and clearing in that
//! order inside destroy_cspace, plus a file-wide report.tcbs
//! census. (3) ACPI checksum spot recount: FADT patched sum
//! and RSDP 36-byte sum recomputed from literal byte templates
//! built from builder constants, deriving the solved adjuster
//! values rather than copying lane mirror literals.
//! (4) Export mint recount: mirrored counter through export
//! and detach cycles 0 to 3 against per-step literals.
//! (5) Harness derivation recount: 21 singles plus a 7-run rc
//! loop plus 24 grid cases plus 10 sidecar cases deriving 62,
//! matching the independent bash run in the verify doc.
//! Test-only: no production code changed. QEMU absent:
//! TESTED only.

use crate::source_pins;
use std::collections::VecDeque;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist after offset {from}"))
        + from
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist"))
}

// ---------------------------------------------------------------------
// (1) WordFrameQueue mirror. The model is an independent deque
// plus sent and received counters. Generated steps mix accepted
// and refused sends, recvs on empty and nonempty queues, and
// round trips; every step asserts depth and both counters
// against the model. Refusals must leave model and queue
// identical, WouldBlock must write nothing, and round_trip
// must restore the prior depth (byte-identical only from an
// empty queue, as the body order implies).
// ---------------------------------------------------------------------

fn words_of(bytes: &[u8]) -> [u64; 8] {
    let mut words = [0u64; 8];
    for (i, w) in words.iter_mut().enumerate() {
        *w = u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap());
    }
    words
}

fn bytes_of(words: &[u64; 8]) -> [u8; 64] {
    let mut bytes = [0u8; 64];
    for (i, w) in words.iter().enumerate() {
        bytes[i * 8..i * 8 + 8].copy_from_slice(&w.to_le_bytes());
    }
    bytes
}

#[test]
fn lane8_wave33_word_queue_pin() {
    use veridian_vfs_proto::wire_transport::WordFrameQueue;
    use veridian_vfs_proto::{VfsError, WIRE_FRAME_BYTES, WIRE_FRAME_WORDS};

    assert_eq!(WIRE_FRAME_WORDS, 8, "frame words literal");
    assert_eq!(WIRE_FRAME_BYTES, 64, "frame bytes literal");
    assert_eq!(WIRE_FRAME_BYTES, WIRE_FRAME_WORDS * 8, "frame bytes are eight words");

    // Fixed length sweep: only exactly 8 words is accepted.
    for len in 0usize..=10 {
        let mut q = WordFrameQueue::new();
        let words: Vec<u64> = (0..len).map(|i| 0x1000 + i as u64).collect();
        let got = q.send_words(&words);
        if len == 8 {
            assert_eq!(got, Ok(()), "len 8 accepted");
            assert_eq!(q.queued_frames(), 1, "len 8 queues one");
            assert_eq!(q.sent_frames(), 1, "len 8 counts one send");
            assert_eq!(q.received_frames(), 0, "len 8 counts no recv yet");
            assert_eq!(q.recv_words(), Ok(words.as_slice().try_into().unwrap()), "len 8 FIFO payload");
            assert_eq!(q.sent_frames(), 1, "len 8 sent stands");
            assert_eq!(q.received_frames(), 1, "len 8 recv counts");
            assert_eq!(q.queued_frames(), 0, "len 8 drained");
        } else {
            assert_eq!(got, Err(VfsError::InvalidMessageSize), "len {len} refused");
            assert_eq!(q.queued_frames(), 0, "len {len} queues nothing");
            assert_eq!(q.sent_frames(), 0, "len {len} moves no send counter");
            assert_eq!(q.received_frames(), 0, "len {len} moves no recv counter");
            assert_eq!(q.recv_words(), Err(VfsError::WouldBlock), "len {len} leaves queue empty");
            assert_eq!(q.sent_frames(), 0, "empty recv moves no send counter");
            assert_eq!(q.received_frames(), 0, "empty recv moves no recv counter");
        }
    }

    // Frame-door sweep: only a whole 64-byte frame is accepted.
    for len in [0usize, 1, 63, 64, 65, 128] {
        let mut q = WordFrameQueue::new();
        let frame: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        let got = q.send_frame(&frame);
        if len == 64 {
            assert_eq!(got, Ok(()), "frame 64 accepted");
            assert_eq!(q.queued_frames(), 1, "frame 64 queues one");
            assert_eq!(q.sent_frames(), 1, "frame 64 counts one send");
            let mut out = [0u8; 64];
            assert_eq!(q.recv_frame(&mut out), Ok(()), "frame 64 recv accepted");
            assert_eq!(out.as_slice(), frame.as_slice(), "frame 64 byte identical");
            assert_eq!(q.received_frames(), 1, "frame 64 recv counts");
            assert_eq!(q.queued_frames(), 0, "frame 64 drained");
        } else {
            assert_eq!(got, Err(VfsError::InvalidMessageSize), "frame len {len} refused");
            assert_eq!(q.queued_frames(), 0, "frame len {len} queues nothing");
            assert_eq!(q.sent_frames(), 0, "frame len {len} moves no send counter");
            assert_eq!(q.received_frames(), 0, "frame len {len} moves no recv counter");
        }
    }

    // Undersized recv buffer refuses before dequeue: depth and
    // counters stand, then a full-size recv still lands the frame.
    {
        let mut q = WordFrameQueue::new();
        let frame: Vec<u8> = (0..64u32).map(|i| 0xA0u8 ^ (i as u8)).collect();
        assert_eq!(q.send_frame(&frame), Ok(()), "undersized setup send");
        let mut small = [9u8; 63];
        assert_eq!(q.recv_frame(&mut small), Err(VfsError::InvalidMessageSize), "undersized recv refused");
        assert_eq!(small, [9u8; 63], "undersized recv writes nothing");
        assert_eq!(q.queued_frames(), 1, "undersized recv dequeues nothing");
        assert_eq!(q.sent_frames(), 1, "undersized recv keeps send counter");
        assert_eq!(q.received_frames(), 0, "undersized recv moves no recv counter");
        let mut out = [0u8; 64];
        assert_eq!(q.recv_frame(&mut out), Ok(()), "full recv after refusal");
        assert_eq!(out.as_slice(), frame.as_slice(), "full recv lands queued frame");
        assert_eq!(q.received_frames(), 1, "full recv counts");
    }

    // WouldBlock writes nothing and moves nothing, repeatedly.
    {
        let mut q = WordFrameQueue::new();
        let mut out = [7u8; 64];
        for _ in 0..3 {
            assert_eq!(q.recv_frame(&mut out), Err(VfsError::WouldBlock), "empty recv_frame blocks");
            assert_eq!(out, [7u8; 64], "empty recv_frame writes nothing");
            assert_eq!(q.recv_words(), Err(VfsError::WouldBlock), "empty recv_words blocks");
            assert_eq!(q.queued_frames(), 0, "empty depth stands");
            assert_eq!(q.sent_frames(), 0, "empty send counter stands");
            assert_eq!(q.received_frames(), 0, "empty recv counter stands");
        }
    }

    // Fixed FIFO: three distinct frames leave in send order.
    {
        let mut q = WordFrameQueue::new();
        let frames: Vec<Vec<u8>> = (0..3u8)
            .map(|f| (0..64u32).map(|i| (f * 64 + i as u8) ^ 0x3C).collect())
            .collect();
        for fr in &frames {
            assert_eq!(q.send_frame(fr), Ok(()), "fifo setup send");
        }
        assert_eq!(q.queued_frames(), 3, "fifo depth three");
        assert_eq!(q.sent_frames(), 3, "fifo sends three");
        for (n, fr) in frames.iter().enumerate() {
            assert_eq!(q.recv_words(), Ok(words_of(fr)), "fifo word order {n}");
        }
        assert_eq!(q.received_frames(), 3, "fifo receives three");
        assert_eq!(q.queued_frames(), 0, "fifo drained in order");
    }

    // Round trip from empty: depth restored, bytes identical,
    // counters advance by the frame count on both sides.
    {
        let mut q = WordFrameQueue::new();
        let original: Vec<u8> = (0..256u32).map(|i| (i * 7 % 253) as u8).collect();
        let mut buf = original.clone();
        assert_eq!(q.round_trip_frames(&mut buf), Ok(()), "round trip accepted");
        assert_eq!(buf, original, "round trip from empty is byte identical");
        assert_eq!(q.queued_frames(), 0, "round trip restores empty depth");
        assert_eq!(q.sent_frames(), 4, "round trip sends four");
        assert_eq!(q.received_frames(), 4, "round trip receives four");
    }

    // Round trip with one frame already queued: depth is
    // restored, but the recv side dequeues the older frame
    // first, so the buffer shifts by one frame and the last
    // own frame remains queued. Derived from the body order
    // (send all, then recv all) rather than the empty case.
    {
        let mut q = WordFrameQueue::new();
        let old: Vec<u8> = (0..64u32).map(|i| 0x11u8.wrapping_add(i as u8)).collect();
        assert_eq!(q.send_frame(&old), Ok(()), "prefilled setup send");
        let a: Vec<u8> = (0..64u32).map(|i| 0x41u8.wrapping_add(i as u8)).collect();
        let b: Vec<u8> = (0..64u32).map(|i| 0x61u8.wrapping_add(i as u8)).collect();
        let c: Vec<u8> = (0..64u32).map(|i| 0x81u8.wrapping_add(i as u8)).collect();
        let mut buf: Vec<u8> = Vec::new();
        buf.extend_from_slice(&a);
        buf.extend_from_slice(&b);
        buf.extend_from_slice(&c);
        assert_eq!(q.round_trip_frames(&mut buf), Ok(()), "prefilled round trip accepted");
        assert_eq!(q.queued_frames(), 1, "round trip restores prior depth");
        assert_eq!(q.sent_frames(), 4, "prefilled sends advance by three");
        assert_eq!(q.received_frames(), 3, "prefilled receives advance by three");
        assert_eq!(&buf[0..64], old.as_slice(), "first recv is the older queued frame");
        assert_eq!(&buf[64..128], a.as_slice(), "second recv is own first frame");
        assert_eq!(&buf[128..192], b.as_slice(), "third recv is own second frame");
        assert_eq!(q.recv_words(), Ok(words_of(&c)), "own last frame remains queued");
        assert_eq!(q.queued_frames(), 0, "prefilled queue drained");
    }

    // Partial round-trip buffer refuses before anything is sent.
    for len in [1usize, 63, 65, 127] {
        let mut q = WordFrameQueue::new();
        let mut buf = vec![0x5Au8; len];
        assert_eq!(q.round_trip_frames(&mut buf), Err(VfsError::InvalidMessageSize), "partial round trip len {len} refused");
        assert_eq!(buf, vec![0x5Au8; len], "partial round trip writes nothing");
        assert_eq!(q.queued_frames(), 0, "partial round trip queues nothing");
        assert_eq!(q.sent_frames(), 0, "partial round trip moves no send counter");
        assert_eq!(q.received_frames(), 0, "partial round trip moves no recv counter");
    }

    // Generated sequence: deterministic LCG drives 360 mixed
    // steps. The model deque predicts every verdict, payload,
    // depth, and counter. Class tallies prove the run exercised
    // each refusal and success class.
    {
        let mut q = WordFrameQueue::new();
        let mut model: VecDeque<[u64; 8]> = VecDeque::new();
        let mut m_sent: u64 = 0;
        let mut m_received: u64 = 0;
        let mut rng: u64 = 0x243F_6A88_85A3_08D3;
        let mut next = move || {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (rng >> 33) as u32
        };
        let mut n_send_ok = 0usize;
        let mut n_send_refused = 0usize;
        let mut n_recv_ok = 0usize;
        let mut n_would_block = 0usize;
        let mut n_round_trip = 0usize;
        for step in 0..360usize {
            match next() % 6 {
                0 => {
                    let lens = [0usize, 1, 7, 8, 8, 9, 16];
                    let len = lens[(next() as usize) % lens.len()];
                    let words: Vec<u64> = (0..len)
                        .map(|j| 0x1000_0000u64 + (step as u64) * 16 + j as u64)
                        .collect();
                    let got = q.send_words(&words);
                    if len == 8 {
                        assert_eq!(got, Ok(()), "step {step} send_words accepted");
                        let mut frame = [0u64; 8];
                        frame.copy_from_slice(&words);
                        model.push_back(frame);
                        m_sent += 1;
                        n_send_ok += 1;
                    } else {
                        assert_eq!(got, Err(VfsError::InvalidMessageSize), "step {step} send_words refused");
                        n_send_refused += 1;
                    }
                }
                1 => {
                    let lens = [63usize, 64, 64, 65];
                    let len = lens[(next() as usize) % lens.len()];
                    let frame: Vec<u8> = (0..len)
                        .map(|j| ((step * 13 + j * 7) % 256) as u8)
                        .collect();
                    let got = q.send_frame(&frame);
                    if len == 64 {
                        assert_eq!(got, Ok(()), "step {step} send_frame accepted");
                        model.push_back(words_of(&frame));
                        m_sent += 1;
                        n_send_ok += 1;
                    } else {
                        assert_eq!(got, Err(VfsError::InvalidMessageSize), "step {step} send_frame refused");
                        n_send_refused += 1;
                    }
                }
                2 => match model.pop_front() {
                    Some(want) => {
                        assert_eq!(q.recv_words(), Ok(want), "step {step} recv_words payload");
                        m_received += 1;
                        n_recv_ok += 1;
                    }
                    None => {
                        assert_eq!(q.recv_words(), Err(VfsError::WouldBlock), "step {step} recv_words blocks");
                        n_would_block += 1;
                    }
                },
                3 => {
                    let lens = [63usize, 64, 128];
                    let len = lens[(next() as usize) % lens.len()];
                    let mut out = vec![0xEEu8; len];
                    let got = q.recv_frame(&mut out);
                    if len < 64 {
                        assert_eq!(got, Err(VfsError::InvalidMessageSize), "step {step} undersized recv refused");
                        assert_eq!(out, vec![0xEEu8; len], "step {step} undersized writes nothing");
                    } else {
                        match model.pop_front() {
                            Some(want) => {
                                assert_eq!(got, Ok(()), "step {step} recv_frame accepted");
                                let want_bytes = bytes_of(&want);
                                assert_eq!(&out[..64], &want_bytes[..], "step {step} recv_frame payload");
                                if len == 128 {
                                    assert_eq!(&out[64..], &[0xEEu8; 64][..], "step {step} recv_frame touches one frame only");
                                }
                                m_received += 1;
                                n_recv_ok += 1;
                            }
                            None => {
                                assert_eq!(got, Err(VfsError::WouldBlock), "step {step} recv_frame blocks");
                                assert_eq!(out, vec![0xEEu8; len], "step {step} blocked writes nothing");
                                n_would_block += 1;
                            }
                        }
                    }
                }
                4 => {
                    let k = (next() as usize) % 4;
                    let mut buf: Vec<u8> = (0..k * 64)
                        .map(|j| ((step * 31 + j) % 256) as u8)
                        .collect();
                    let mut sim = model.clone();
                    for fr in buf.chunks(64) {
                        sim.push_back(words_of(fr));
                    }
                    let mut want_buf = buf.clone();
                    for slot in want_buf.chunks_mut(64) {
                        match sim.pop_front() {
                            Some(w) => slot.copy_from_slice(&bytes_of(&w)),
                            None => panic!("step {step} model round trip underflow"),
                        }
                    }
                    assert_eq!(q.round_trip_frames(&mut buf), Ok(()), "step {step} round trip accepted");
                    assert_eq!(buf, want_buf, "step {step} round trip shift semantics");
                    model = sim;
                    m_sent += k as u64;
                    m_received += k as u64;
                    n_round_trip += 1;
                }
                _ => {
                    let lens = [1usize, 63, 65];
                    let len = lens[(next() as usize) % lens.len()];
                    let mut buf = vec![0x5Au8; len];
                    assert_eq!(q.round_trip_frames(&mut buf), Err(VfsError::InvalidMessageSize), "step {step} partial round trip refused");
                    assert_eq!(buf, vec![0x5Au8; len], "step {step} partial writes nothing");
                    n_send_refused += 1;
                }
            }
            assert_eq!(q.queued_frames(), model.len(), "step {step} depth matches model");
            assert_eq!(q.sent_frames(), m_sent, "step {step} sent counter matches model");
            assert_eq!(q.received_frames(), m_received, "step {step} received counter matches model");
        }
        assert!(n_send_ok > 0, "generated run accepted sends");
        assert!(n_send_refused > 0, "generated run refused sends");
        assert!(n_recv_ok > 0, "generated run accepted recvs");
        assert!(n_would_block > 0, "generated run hit WouldBlock");
        assert!(n_round_trip > 0, "generated run ran round trips");
        while let Some(want) = model.pop_front() {
            assert_eq!(q.recv_words(), Ok(want), "generated drain order");
            m_received += 1;
        }
        assert_eq!(q.queued_frames(), 0, "generated queue drained");
        assert_eq!(q.sent_frames(), m_sent, "generated final sent");
        assert_eq!(q.received_frames(), m_received, "generated final received");
    }

    // Guard census: host exact-8 guard in the production region
    // of wire_transport, guest range guard twice in runtime.rs
    // (send_words and send_words_with_caps). The host refusal
    // of partial sends (length 1 above) is stricter than the
    // guest range guard by design: the frame door only ever
    // emits whole frames, so nothing is padded short.
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let wt_prod_end = wt.find("#[cfg(test)]").expect("wire_transport test region");
    let wt_prod = &wt[..wt_prod_end];
    assert_eq!(count(&wt_prod, "if words.len() != WIRE_FRAME_WORDS {"), 1, "host exact-8 guard census");
    assert_eq!(count(&wt, "pub fn send_words(&mut self, words: &[u64]) -> VfsResult<()> {"), 1, "host send_words definition census");
    assert_eq!(count(&wt, "fn word_queue_send_refuses_empty_oversize_and_partial_sends()"), 1, "production guard pin census");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    assert_eq!(count(&runtime, "if words.is_empty() || words.len() > 8 {"), 2, "guest range guard census: both send doors");
    assert_eq!(count(&runtime, "pub(crate) fn send_words(endpoint_cptr: u64, label: u64, words: &[u64]) -> u64 {"), 1, "guest send_words census");
    assert_eq!(count(&runtime, "pub(crate) fn send_words_with_caps("), 1, "guest send_words_with_caps census");
    let codec = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_codec.rs");
    assert_eq!(count(&codec, "pub const WIRE_FRAME_WORDS: usize = 8;"), 1, "frame words literal census ties both guards to 8");
}

// ---------------------------------------------------------------------
// (2) TCB precedence recount. Independent first-occurrence
// search inside the destroy_cspace window: TCB preflight,
// candidate overflow, mapped refusal, range preflight, and
// Phase-2 clearing in that order. File-wide report.tcbs
// census: no touch anywhere, one zero init in destroy, the
// snapshot count is the only other tcbs tally.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave33_tcb_precedence_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");

    let tcb = "cspace still owns a TCB object (A3 ordering)";
    let overflow = "cspace object overflow";
    let mapped = "frame still mapped (unmap before cspace destroy)";
    let range = "untyped range overflow";

    assert_eq!(count(&destroy, tcb), 2, "destroy TCB refusal census");
    assert_eq!(count(&destroy, overflow), 1, "destroy overflow census");
    assert_eq!(count(&destroy, mapped), 1, "destroy mapped census");
    assert_eq!(count(&destroy, range), 2, "destroy range census: preflight plus Phase-3 defense");
    assert_eq!(count(&destroy, "let mut candidates:"), 1, "destroy collection census");
    assert_eq!(count(&destroy, "// Phase 2:"), 1, "destroy Phase-2 census");
    assert_eq!(count(&destroy, ".remove(i)"), 1, "destroy clearing census");
    assert_eq!(count(&destroy, "Ok(report)"), 1, "destroy Ok return census");

    let tcb_at = idx(&destroy, tcb);
    let cands_at = idx(&destroy, "let mut candidates:");
    let overflow_at = idx(&destroy, overflow);
    let mapped_at = idx(&destroy, mapped);
    let range_at = idx(&destroy, range);
    let phase2_at = idx(&destroy, "// Phase 2:");
    let clearing_at = idx(&destroy, ".remove(i)");
    assert!(tcb_at < overflow_at, "chain: TCB before overflow");
    assert!(overflow_at < mapped_at, "chain: overflow before mapped");
    assert!(mapped_at < range_at, "chain: mapped before range");
    assert!(range_at < clearing_at, "chain: range before clearing");
    assert!(
        tcb_at < overflow_at && overflow_at < mapped_at && mapped_at < range_at && range_at < clearing_at,
        "tasked chain: TCB, overflow, mapped, range, clearing"
    );
    assert!(tcb_at < cands_at && cands_at < overflow_at, "collection sits between TCB preflight and its overflow");
    assert!(range_at < phase2_at && phase2_at < clearing_at, "range preflight before Phase-2 comment and clearing");
    let tcb_second = find_after(&destroy, clearing_at, tcb);
    assert!(tcb_second > clearing_at, "second TCB occurrence follows clearing");

    // File-wide report.tcbs census.
    assert_eq!(count(&space, "report.tcbs"), 0, "file-wide: no report.tcbs touch");
    assert_eq!(count(&space, "tcbs: 0,"), 1, "file-wide: one zero init");
    assert_eq!(count(&destroy, "tcbs: 0,"), 1, "destroy: zero init census");
    assert_eq!(count(&destroy, "space.tcbs"), 0, "destroy never reads the TCB registry");
    assert_eq!(count(&space, "pub tcbs: usize,"), 2, "file-wide: two tcbs fields (snapshot and report)");
    assert_eq!(
        count(&space, "tcbs: space.tcbs.iter().flatten().count(),"),
        1,
        "file-wide: snapshot tally census"
    );
    let report_decl = window(&space, "pub struct DestroyCspaceReport {", "pub fn cspace_has_tcb_caps");
    assert_eq!(count(&report_decl, "pub tcbs: usize,"), 1, "report decl carries one tcbs field");
    let init_at = idx(&destroy, "tcbs: 0,");
    let phase3_at = idx(&destroy, "Phase 3: free unreferenced objects");
    let ok_at = idx(&destroy, "Ok(report)");
    assert!(tcb_second < init_at && init_at < phase3_at && phase3_at < ok_at, "both TCB refusals precede init, Phase-3, and Ok");
    let arm = window(&destroy, "CapType::Tcb => {", "CapType::Frame => {");
    assert!(count(&arm, "continue;") >= 1, "Phase-3 Tcb arm continues");
    assert_eq!(count(&arm, "report."), 0, "Phase-3 Tcb arm counts nothing");
    assert_eq!(count(&arm, "space.tcbs"), 0, "Phase-3 Tcb arm clears nothing");
}

// ---------------------------------------------------------------------
// (3) ACPI checksum spot recount. Templates are built here
// from plain literals (signature and OEM byte strings, the
// GPA chain arithmetic, the PM port arithmetic) and solved
// with wrapping sums. The solved adjusters must come out at
// 217 (RSDP legacy), 77 (RSDP extended), and 100 (FADT with
// FIRMWARE_CTRL patched), and each solved template must equal
// the production builder output byte for byte. Production
// constants are asserted equal to the literals, so a drift in
// either direction fails.
// ---------------------------------------------------------------------

fn wrapping_sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
}

#[test]
fn lane8_wave33_acpi_checksum_pin() {
    use crate::linux_boot::{
        build_linux_guest_fadt, build_linux_guest_rsdp, LINUX_GUEST_ACPI_PM_TIMER_PORT,
        LINUX_GUEST_DSDT_GPA, LINUX_GUEST_FACS_GPA, LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN,
        LINUX_GUEST_MADT_GPA, LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN, LINUX_GUEST_RSDT_GPA,
        LINUX_GUEST_XSDT_GPA,
    };

    // Literal GPA chain from the BIOS window start.
    let rsdp_gpa: u64 = 0x000E_0000;
    let rsdt_gpa = rsdp_gpa + 48;
    let fadt_gpa = rsdt_gpa + 48;
    let madt_gpa = fadt_gpa + 224;
    let xsdt_gpa = madt_gpa + 64;
    let dsdt_gpa = xsdt_gpa + 64;
    let facs_gpa = dsdt_gpa + 72;
    let pm_port: u16 = 0xc100 + 8;
    assert_eq!(rsdt_gpa, 0x000E_0030, "literal RSDT GPA");
    assert_eq!(fadt_gpa, 0x000E_0060, "literal FADT GPA");
    assert_eq!(madt_gpa, 0x000E_0140, "literal MADT GPA");
    assert_eq!(xsdt_gpa, 0x000E_0180, "literal XSDT GPA");
    assert_eq!(dsdt_gpa, 0x000E_01C0, "literal DSDT GPA");
    assert_eq!(facs_gpa, 0x000E_0208, "literal FACS GPA");
    assert_eq!(pm_port, 0xc108, "literal PM timer port");

    // Production constants must equal the literals.
    assert_eq!(LINUX_GUEST_RSDP_GPA, rsdp_gpa, "production RSDP GPA literal");
    assert_eq!(LINUX_GUEST_RSDT_GPA, rsdt_gpa, "production RSDT GPA literal");
    assert_eq!(LINUX_GUEST_FADT_GPA, fadt_gpa, "production FADT GPA literal");
    assert_eq!(LINUX_GUEST_MADT_GPA, madt_gpa, "production MADT GPA literal");
    assert_eq!(LINUX_GUEST_XSDT_GPA, xsdt_gpa, "production XSDT GPA literal");
    assert_eq!(LINUX_GUEST_DSDT_GPA, dsdt_gpa, "production DSDT GPA literal");
    assert_eq!(LINUX_GUEST_FACS_GPA, facs_gpa, "production FACS GPA literal");
    assert_eq!(LINUX_GUEST_ACPI_PM_TIMER_PORT, pm_port, "production PM port literal");
    assert_eq!(LINUX_GUEST_RSDP_LEN, 36, "production RSDP length literal");
    assert_eq!(LINUX_GUEST_FADT_LEN, 220, "production FADT length literal");

    // RSDP template from literals, checksums zeroed.
    let mut rsdp = [0u8; 36];
    rsdp[0..8].copy_from_slice(b"RSD PTR ");
    rsdp[9..15].copy_from_slice(b"VERIDN");
    rsdp[15] = 2;
    rsdp[0x10..0x14].copy_from_slice(&(rsdt_gpa as u32).to_le_bytes());
    rsdp[0x14..0x18].copy_from_slice(&36u32.to_le_bytes());
    rsdp[0x18..0x20].copy_from_slice(&xsdt_gpa.to_le_bytes());
    assert_eq!(wrapping_sum(&rsdp[..20]), 39, "derived zeroed legacy cover sum");
    let legacy = 0u8.wrapping_sub(wrapping_sum(&rsdp[..20]));
    assert_eq!(legacy, 217, "derived RSDP legacy adjuster");
    rsdp[8] = legacy;
    assert_eq!(wrapping_sum(&rsdp[..20]), 0, "legacy cover sums to zero after solve");
    assert_eq!(wrapping_sum(&rsdp), 179, "derived zeroed extended cover sum");
    let extended = 0u8.wrapping_sub(wrapping_sum(&rsdp));
    assert_eq!(extended, 77, "derived RSDP extended adjuster");
    rsdp[0x20] = extended;
    assert_eq!(wrapping_sum(&rsdp), 0, "full 36-byte RSDP sums to zero");
    assert_eq!(wrapping_sum(&rsdp[..20]), 0, "first 20 bytes still sum to zero");
    let built_rsdp = build_linux_guest_rsdp();
    assert_eq!(rsdp.as_slice(), built_rsdp.as_slice(), "literal RSDP template equals builder");
    assert_eq!(built_rsdp[8], 217, "builder legacy adjuster anchor");
    assert_eq!(built_rsdp[0x20], 77, "builder extended adjuster anchor");

    // FADT template from literals, checksum zeroed. First the
    // unpatched form (FIRMWARE_CTRL zero, DSDT stamp present):
    // its solved adjuster is 124. Patching in the FACS GPA
    // bytes (sum 24) without re-solving breaks the sum by 24;
    // re-solving lands on 100, the patched anchor.
    let mut fadt = [0u8; 220];
    fadt[0..4].copy_from_slice(b"FACP");
    fadt[4..8].copy_from_slice(&220u32.to_le_bytes());
    fadt[8] = 2;
    fadt[10..16].copy_from_slice(b"VERIDN");
    fadt[16..24].copy_from_slice(b"VERIDN  ");
    fadt[24..28].copy_from_slice(&1u32.to_le_bytes());
    fadt[28..32].copy_from_slice(b"VERD");
    fadt[32..36].copy_from_slice(&1u32.to_le_bytes());
    fadt[40..44].copy_from_slice(&(dsdt_gpa as u32).to_le_bytes());
    fadt[76..80].copy_from_slice(&(pm_port as u32).to_le_bytes());
    fadt[91] = 4;
    fadt[208] = 1;
    fadt[209] = 32;
    fadt[210] = 0;
    fadt[211] = 3;
    fadt[212..220].copy_from_slice(&(pm_port as u64).to_le_bytes());
    let unpatched_adjuster = 0u8.wrapping_sub(wrapping_sum(&fadt));
    assert_eq!(unpatched_adjuster, 124, "derived unpatched FADT adjuster");
    fadt[9] = unpatched_adjuster;
    assert_eq!(wrapping_sum(&fadt), 0, "unpatched FADT sums to zero");
    let facs_bytes = (facs_gpa as u32).to_le_bytes();
    assert_eq!(facs_bytes, [0x08, 0x02, 0x0E, 0x00], "literal FACS GPA bytes");
    assert_eq!(wrapping_sum(&facs_bytes), 24, "derived FACS GPA byte sum");
    let mut stale = fadt;
    stale[36..40].copy_from_slice(&facs_bytes);
    assert_eq!(wrapping_sum(&stale), 24, "patch without re-solve breaks sum by GPA byte sum");
    let mut patched = stale;
    patched[9] = 0;
    let patched_adjuster = 0u8.wrapping_sub(wrapping_sum(&patched));
    assert_eq!(patched_adjuster, 100, "derived patched FADT adjuster");
    assert_eq!(
        patched_adjuster,
        unpatched_adjuster.wrapping_sub(wrapping_sum(&facs_bytes)),
        "patched adjuster drops by the GPA byte sum"
    );
    patched[9] = patched_adjuster;
    assert_eq!(wrapping_sum(&patched), 0, "patched FADT sums to zero");
    let built_fadt = build_linux_guest_fadt();
    assert_eq!(patched.as_slice(), built_fadt.as_slice(), "literal patched FADT template equals builder");
    assert_eq!(built_fadt[9], 100, "builder FADT adjuster anchor");
    assert_eq!(wrapping_sum(&built_fadt), 0, "builder FADT patched sum");

    // Builder-body census: each adjuster site once, stamps
    // before the FADT solve.
    let linux_boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    assert_eq!(count(&linux_boot, "rsdp[8] = 0u8.wrapping_sub(first20);"), 1, "legacy adjuster site census");
    assert_eq!(count(&linux_boot, "rsdp[0x20] = 0u8.wrapping_sub(extended);"), 1, "extended adjuster site census");
    assert_eq!(count(&linux_boot, "fadt[9] = 0u8.wrapping_sub(sum);"), 1, "FADT adjuster site census");
    assert_eq!(count(&linux_boot, "fadt[36..40].copy_from_slice"), 1, "FIRMWARE_CTRL stamp census");
    assert_eq!(count(&linux_boot, "fadt[40..44].copy_from_slice"), 1, "DSDT stamp census");
    let fadt_body = window(&linux_boot, "pub fn build_linux_guest_fadt()", "pub fn build_linux_guest_madt()");
    assert!(idx(&fadt_body, "fadt[36..40]") < idx(&fadt_body, "fadt[9] = 0u8.wrapping_sub(sum);"), "FIRMWARE_CTRL stamp precedes solve");
    assert!(idx(&fadt_body, "fadt[40..44]") < idx(&fadt_body, "fadt[9] = 0u8.wrapping_sub(sum);"), "DSDT stamp precedes solve");
    assert_eq!(count(&linux_boot, "pub const LINUX_GUEST_RSDP_LEN: usize = 36;"), 1, "RSDP length literal census");
    assert_eq!(count(&linux_boot, "pub const LINUX_GUEST_FADT_LEN: usize = 220;"), 1, "FADT length literal census");
}

// ---------------------------------------------------------------------
// (4) Export mint recount. Real vb_decide sessions. The mint
// counter has no public accessor, so it is mirrored from the
// dispatch body rules: Ready entry arms it at 1, only the
// Export and ExportAck arm on an unexported session mints (id
// takes the counter, counter saturating-adds one), and the
// detach pair never writes it (census below). Observable
// literals per step: held export_id and full sub-state;
// mirrored counter asserted at every step. Cycles 0 to 3 mint
// once in cycle 0; every later export dispatch is a standing
// re-export at id 1, counter 2.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave33_export_mint_pin() {
    use crate::vb_decide::{
        dispatch, VbDispatchError, VbDispatchEvent, VbDispatchOp, VbHello, VbHelloNegotiated,
        VbReadySubState, VbSession, VbSessionEvent,
    };

    fn ready_session() -> (VbSession, VbHelloNegotiated) {
        let mut s = VbSession::new();
        match s.on_hello(VbHello::new(1, 1, u32::MAX)) {
            VbSessionEvent::HelloAccepted(n) => {
                assert!(s.is_ready(), "hello accepted into Ready");
                (s, n)
            }
            other => panic!("unexpected hello event {other:?}"),
        }
    }

    fn accepted(s: &mut VbSession, op: VbDispatchOp, negotiated: VbHelloNegotiated, label: &str) {
        assert_eq!(
            dispatch(s, op),
            Ok(VbDispatchEvent::Accepted { op, negotiated }),
            "{label}: accepted with held negotiation"
        );
    }

    let exported_only = VbReadySubState {
        attached: false,
        attach_acknowledged: false,
        exported: true,
        tagged: false,
        export_id: 1,
    };
    let acked_tagged = VbReadySubState {
        attached: true,
        attach_acknowledged: true,
        exported: true,
        tagged: true,
        export_id: 1,
    };
    let detached_tagged = VbReadySubState {
        attached: false,
        attach_acknowledged: false,
        exported: true,
        tagged: true,
        export_id: 1,
    };

    let (mut s, negotiated) = ready_session();
    let mut counter: u64 = 1;
    assert_eq!(counter, 1, "entry counter literal 1 (Ready re-arm)");
    assert_eq!(s.export_id(), 0, "entry holds no minted id");
    assert_eq!(s.ready_sub_state(), VbReadySubState::EMPTY, "entry sub-state EMPTY");

    // Gate refusal mints nothing.
    match dispatch(&mut s, VbDispatchOp::Attach) {
        Err(VbDispatchError::BadState { .. }) => {}
        other => panic!("pre-export Attach must refuse BadState, got {other:?}"),
    }
    assert_eq!(counter, 1, "refused Attach moves no counter");
    assert_eq!(s.export_id(), 0, "refused Attach mints no id");

    // Cycle 0: first Export mints id 1, counter to 2. AttachAck,
    // FuncReq 7, and Ping stand; cross-kind repeats remint nothing.
    accepted(&mut s, VbDispatchOp::Export, negotiated, "cycle 0 Export");
    counter = counter.saturating_add(1);
    assert_eq!(counter, 2, "cycle 0 counter after mint literal 2");
    assert_eq!(s.export_id(), 1, "cycle 0 minted id literal 1");
    assert_eq!(s.ready_sub_state(), exported_only, "cycle 0 post-mint sub-state");
    accepted(&mut s, VbDispatchOp::AttachAck, negotiated, "cycle 0 AttachAck");
    assert_eq!(counter, 2, "cycle 0 AttachAck mints nothing");
    accepted(&mut s, VbDispatchOp::FuncReq { request_id: 7 }, negotiated, "cycle 0 FuncReq");
    assert_eq!(counter, 2, "cycle 0 FuncReq moves no counter");
    assert!(s.is_func_request_outstanding(7), "cycle 0 func 7 outstanding");
    accepted(&mut s, VbDispatchOp::Ping { tag: 3, nonce: 4 }, negotiated, "cycle 0 Ping");
    assert_eq!(counter, 2, "cycle 0 Ping moves no counter");
    assert_eq!(s.ready_sub_state(), acked_tagged, "cycle 0 acked tagged sub-state");
    for op in [VbDispatchOp::ExportAck, VbDispatchOp::Export] {
        accepted(&mut s, op, negotiated, "cycle 0 standing re-export");
        assert_eq!(counter, 2, "cycle 0 re-export moves no counter");
        assert_eq!(s.export_id(), 1, "cycle 0 re-export keeps id 1");
        assert_eq!(s.ready_sub_state(), acked_tagged, "cycle 0 re-export leaves sub-state standing");
        assert!(s.is_func_request_outstanding(7), "cycle 0 re-export leaves func 7");
        assert!(s.outstanding_ping().is_some(), "cycle 0 re-export leaves ping");
    }

    // Detach ends cycle 0: attach flags clear, func and ping
    // forgotten, exported, tagged, and id 1 stand, counter 2.
    accepted(&mut s, VbDispatchOp::Detach, negotiated, "cycle 0 Detach");
    assert_eq!(counter, 2, "Detach moves no counter");
    assert_eq!(s.export_id(), 1, "Detach keeps id 1 standing");
    assert_eq!(s.ready_sub_state(), detached_tagged, "cycle 0 detached sub-state");
    assert!(!s.is_func_request_outstanding(7), "Detach forgets func 7");
    assert_eq!(s.outstanding_ping(), None, "Detach forgets ping");

    // Cycle 1: Attach, standing ExportAck, AttachAck, fresh FuncReq.
    accepted(&mut s, VbDispatchOp::Attach, negotiated, "cycle 1 Attach");
    assert_eq!(counter, 2, "cycle 1 Attach mints nothing");
    assert_eq!(
        s.ready_sub_state(),
        VbReadySubState { attached: true, attach_acknowledged: false, exported: true, tagged: true, export_id: 1 },
        "cycle 1 Attach sets attached alone"
    );
    accepted(&mut s, VbDispatchOp::ExportAck, negotiated, "cycle 1 ExportAck");
    assert_eq!(counter, 2, "cycle 1 ExportAck remints nothing");
    assert_eq!(s.export_id(), 1, "cycle 1 ExportAck keeps id 1");
    accepted(&mut s, VbDispatchOp::AttachAck, negotiated, "cycle 1 AttachAck");
    assert_eq!(counter, 2, "cycle 1 AttachAck mints nothing");
    assert_eq!(s.ready_sub_state(), acked_tagged, "cycle 1 acked sub-state");
    accepted(&mut s, VbDispatchOp::FuncReq { request_id: 7 }, negotiated, "cycle 1 FuncReq");
    assert_eq!(counter, 2, "cycle 1 FuncReq moves no counter");
    assert!(s.is_func_request_outstanding(7), "cycle 1 func 7 fresh after detach");

    // Cycle 2: DetachAck, standing Export, AttachAck first.
    accepted(&mut s, VbDispatchOp::DetachAck, negotiated, "cycle 2 DetachAck");
    assert_eq!(counter, 2, "cycle 2 DetachAck moves no counter");
    assert_eq!(s.ready_sub_state(), detached_tagged, "cycle 2 detached sub-state");
    assert!(!s.is_func_request_outstanding(7), "cycle 2 DetachAck forgets func 7");
    accepted(&mut s, VbDispatchOp::Export, negotiated, "cycle 2 Export");
    assert_eq!(counter, 2, "cycle 2 Export remints nothing");
    assert_eq!(s.export_id(), 1, "cycle 2 Export keeps id 1");
    assert_eq!(s.ready_sub_state(), detached_tagged, "cycle 2 Export leaves sub-state standing");
    accepted(&mut s, VbDispatchOp::AttachAck, negotiated, "cycle 2 AttachAck");
    assert_eq!(counter, 2, "cycle 2 AttachAck mints nothing");
    assert_eq!(s.ready_sub_state(), acked_tagged, "cycle 2 acked sub-state");

    // Cycle 3: Detach, standing ExportAck, AttachAck.
    accepted(&mut s, VbDispatchOp::Detach, negotiated, "cycle 3 Detach");
    assert_eq!(counter, 2, "cycle 3 Detach moves no counter");
    assert_eq!(s.ready_sub_state(), detached_tagged, "cycle 3 detached sub-state");
    accepted(&mut s, VbDispatchOp::ExportAck, negotiated, "cycle 3 ExportAck");
    assert_eq!(counter, 2, "cycle 3 ExportAck remints nothing");
    assert_eq!(s.export_id(), 1, "cycle 3 ExportAck keeps id 1");
    accepted(&mut s, VbDispatchOp::AttachAck, negotiated, "cycle 3 AttachAck");
    assert_eq!(counter, 2, "final mirrored counter literal 2 after cycles 0 to 3");
    assert_eq!(s.export_id(), 1, "final id literal 1 after cycles 0 to 3");
    assert_eq!(s.ready_sub_state(), acked_tagged, "cycle 3 acked sub-state");

    // ExportAck alone on a fresh epoch mints exactly as Export.
    let (mut ack_first, ack_negotiated) = ready_session();
    let mut ack_counter: u64 = 1;
    assert_eq!(ack_first.export_id(), 0, "ack-first entry holds no id");
    accepted(&mut ack_first, VbDispatchOp::ExportAck, ack_negotiated, "ack-first ExportAck");
    ack_counter = ack_counter.saturating_add(1);
    assert_eq!(ack_counter, 2, "ack-first counter after mint literal 2");
    assert_eq!(ack_first.export_id(), 1, "ack-first minted id literal 1");
    assert_eq!(ack_first.ready_sub_state(), exported_only, "ack-first sub-state");
    accepted(&mut ack_first, VbDispatchOp::AttachAck, ack_negotiated, "ack-first AttachAck");
    assert_eq!(ack_counter, 2, "ack-first AttachAck mints nothing");

    // A fresh session is a fresh epoch: the counter re-arms at
    // 1 on Ready entry, so its first Export mints id 1 again.
    let (mut fresh_epoch, fresh_negotiated) = ready_session();
    accepted(&mut fresh_epoch, VbDispatchOp::Export, fresh_negotiated, "fresh epoch Export");
    assert_eq!(fresh_epoch.export_id(), 1, "fresh epoch mint literal 1 again");
    assert_eq!(fresh_epoch.ready_sub_state(), exported_only, "fresh epoch sub-state");

    // Body-rule census in the production region of vb_decide.
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    let prod_end = vb.find("#[cfg(test)]").expect("test region marker");
    let prod = &vb[..prod_end];
    assert_eq!(count(&prod, "next_export_id"), 6, "counter name census: field, init, re-arm, mint arm three");
    assert_eq!(count(&prod, "next_export_id: 1,"), 1, "counter init census in new");
    assert_eq!(count(&prod, "self.next_export_id = 1;"), 1, "counter re-arm census on Ready entry");
    let mint = "session.next_export_id = session.next_export_id.saturating_add(1);";
    assert_eq!(count(&prod, mint), 1, "sole mint advance census");

    let export = window(&prod, "VbDispatchOp::Export | VbDispatchOp::ExportAck => {", "VbDispatchOp::Attach => {");
    assert_eq!(count(&export, "next_export_id"), 3, "export arm counter census");
    assert_eq!(count(&export, "if !session.sub_state.exported {"), 1, "export guard census");
    assert_eq!(count(&export, "session.sub_state.export_id = session.next_export_id;"), 1, "export id assignment census");
    assert_eq!(count(&export, mint), 1, "export advance census in export arm");
    assert!(idx(&export, "if !session.sub_state.exported {") < idx(&export, "session.sub_state.export_id = session.next_export_id;"), "mint order: guard before id assignment");
    assert!(idx(&export, "session.sub_state.export_id = session.next_export_id;") < idx(&export, mint), "mint order: id assignment before advance");

    let detach = window(&prod, "VbDispatchOp::Detach | VbDispatchOp::DetachAck => {", "VbDispatchOp::FuncReq");
    assert_eq!(count(&detach, "next_export_id"), 0, "Detach arm never names the counter");
    assert_eq!(count(&detach, "sub_state.export_id ="), 0, "Detach arm never writes the id");
    assert_eq!(count(&detach, "sub_state.exported ="), 0, "Detach arm never writes exported");
    assert_eq!(count(&detach, "session.sub_state.attached = false;"), 1, "Detach arm clears attached once");
    assert_eq!(count(&detach, "session.sub_state.attach_acknowledged = false;"), 1, "Detach arm clears the ack once");
    assert_eq!(count(&detach, "session.func_correlation.clear()"), 1, "Detach arm forgets func table once");
    assert_eq!(count(&detach, "session.ping_outstanding = None"), 1, "Detach arm forgets ping once");
    assert!(idx(&detach, "session.sub_state.attached = false;") < idx(&detach, "session.sub_state.attach_acknowledged = false;"), "Detach order: attached before ack");
    assert!(idx(&detach, "session.sub_state.attach_acknowledged = false;") < idx(&detach, "session.func_correlation.clear()"), "Detach order: ack before func forget");
    assert!(idx(&detach, "session.func_correlation.clear()") < idx(&detach, "session.ping_outstanding = None"), "Detach order: func before ping forget");
}

// ---------------------------------------------------------------------
// (5) Harness derivation recount. Textual ok sites in
// tools/test_first_boot_harness.sh: 24 sites, of which the rc
// loop site runs 7 times, the grid site inside check_backend
// runs once per call site (24), and the sidecar loop site
// runs once per writer case (10). The remaining 21 run once.
// Derivation: 21 + 7 + 24 + 10 = 62. The independent bash run
// is recorded in the verify doc.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave33_harness_derivation_pin() {
    let harness = source_pins::read_anchor("tools/test_first_boot_harness.sh");
    let mut ok_sites = 0usize;
    let mut rc_site = 0usize;
    let mut grid_site = 0usize;
    let mut grid_calls = 0usize;
    let mut sidecar_site = 0usize;
    for line in harness.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("ok \"") {
            ok_sites += 1;
        }
        if trimmed.starts_with("ok \"runner rc $want_rc") {
            rc_site += 1;
        }
        if trimmed.starts_with("ok \"$label (backend=$got)\"") {
            grid_site += 1;
        }
        if trimmed.starts_with("ok \"$label\"") {
            sidecar_site += 1;
        }
        if line.starts_with("check_backend \"") {
            grid_calls += 1;
        }
    }
    // Wave47 lane9: +4 accel singles: 25 -> 29 ok sites.
    assert_eq!(ok_sites, 29, "textual ok site census (wave47: +4 accel singles)");
    assert_eq!(count(&harness, "check_sidecar_case \"append_sidecar:"), 9, "sidecar writer case census (wave35: FOO-KVM case inlined)");
    assert_eq!(sidecar_site, 1, "sidecar loop ok site census");
    assert_eq!(rc_site, 1, "rc loop ok site census");
    assert_eq!(grid_site, 1, "grid ok site census inside check_backend");
    assert_eq!(grid_calls, 24, "derivation grid call census");
    assert_eq!(count(&harness, "ok() {"), 1, "ok helper definition census");
    assert_eq!(count(&harness, "bad() {"), 1, "bad helper definition census");
    assert_eq!(count(&harness, "check_backend() {"), 1, "check_backend definition census");
    assert_eq!(count(&harness, "check_sidecar_case() {"), 1, "check_sidecar_case definition census");
    assert_eq!(count(&harness, "first-boot harness self-tests: $pass passed, $fail failed"), 1, "summary line census");

    let loop_line = "for want_rc in 0 1 77 124 126 127 2; do";
    assert_eq!(count(&harness, loop_line), 1, "rc propagation loop census");
    let list_start = idx(&harness, "for want_rc in ") + "for want_rc in ".len();
    let list_end = find_after(&harness, list_start, "; do");
    let vals: Vec<&str> = harness[list_start..list_end].split_whitespace().collect();
    assert_eq!(vals, vec!["0", "1", "77", "124", "126", "127", "2"], "runner rc list literal");
    assert_eq!(vals.len(), 7, "rc loop iteration census");
    assert_eq!(count(&harness, "STUB_RUNNER_RC=\"$want_rc\""), 1, "stub rc wiring census");
    assert_eq!(count(&harness, "runner rc $want_rc -> harness rc $want_rc via exec (no collapse)"), 1, "loop ok label census");
    assert_eq!(count(&harness, "runner not executable"), 1, "missing-runner guard census");

    let singles = ok_sites - rc_site - grid_site - sidecar_site;
    assert_eq!(singles, 26, "single-run ok site census (wave47: 22 + 4 accel singles)");
    assert_eq!(singles + vals.len() + grid_calls + 9, 66, "derived harness execution census: 26 singles + 7 rc-loop + 24 grid + 9 sidecar-function cases (wave47)");
}
