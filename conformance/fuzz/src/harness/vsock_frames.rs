//! Harness 3 — **vsock frames**.
//!
//! The pinned parser of `vmm_smoke/src/virtio/vsock.rs`: TX-queue
//! packets land through `VsockDevice::service_doorbell` →
//! `on_tx_chain`'s fixed validation order (structure → length → cids
//! → ports → type → op → flags → per-op payload), `dispatch`'s
//! connection-table rules, and the RX/event parking legs. Every
//! corpus case rides the REAL queue machinery — a packet is laid in
//! guest RAM behind a (possibly split) descriptor chain, posted on
//! the named queue's avail ring, and the doorbell GPA serviced.
//!
//! Device bring-up mirrors `r31_2::host`/`r31_4`: BARs programmed,
//! `{INDIRECT|EVENT_IDX} + VERSION_1` negotiated, all three queues
//! enabled at `G0/G1/G2`, `host_cid = 2`.
//!
//! **Input encoding** (documented in `README.md`): a sequence of
//! packet records — `[q:u8, split:u8, fl:u8, len:u16][payload]` —
//! replayed in order against ONE device, so connection state carries
//! across records (DupRequest, dead-tuple RST, credit-window attacks
//! need the sequence). `q ∈ {0=RX,1=TX,2=EVENT,else=TX}`. `split`
//! splits the payload across a 2-descriptor chain at that byte (0 =
//! single; covers the gather boundary in `on_tx_chain`). `fl` bit0
//! inverts the chain's WRITE flag (TX-writeable → `TxDescWritable`,
//! RX-unwritable → `RxDescNotWritable`); `fl` bit1 lays the chain
//! through an INDIRECT shell (outer desc → `ITAB`, entries carry the
//! direction bits). Chain descriptors reuse indices 0/1 per record;
//! avail posts advance the ring cursor (ring[slot] = head,
//! idx = per-queue counter+1).
//!
//! Endpoint: an accept-everything endpoint so REQUESTs establish —
//! `Verdict::Accept` on `on_connect` — exercising conn-table insert,
//! RW credit, SHUTDOWN/RST teardown paths.
//!
//! **guest_control transfers**: `frame_decode` totality (random
//! packet bodies), `validate_feature_set` packed-field policy (flags
//! vs op legality), plus generic sequence attacks (out-of-order
//! ops, duplicate REQUEST, dead-tuple traffic) — all in `sweep`.

use crate::corpus;
use crate::host::{self, geom, put_desc, put_gdesc, post_avail, QMAX, BUF, G0, G1, G2, RAM_LEN};
use crate::prng::SplitMix64;
use crate::vmm_virtio::queue::ValidatedDesc;
use crate::vmm_virtio::vsock::{
    self as vs, ConnEvent, Verdict, VsockDevice, VsockEndpoint, VSOCK_GUEST_CID,
};

/// Accept every connect; remember nothing — the conn table fills
/// toward `MAX_CONNS` so capacity-refusal stays reachable.
struct AcceptAll;

impl VsockEndpoint for AcceptAll {
    fn on_connect(&mut self, _local_port: u32, _peer_cid: u64, _peer_port: u32) -> Verdict {
        Verdict::Accept
    }
    fn on_conn(&mut self, _conn: &mut vs::VsockConn, _event: ConnEvent) {}
}

/// Armed vsock device + RAM, r31_4's shape.
fn arm() -> (VsockDevice<'static>, crate::vmm_virtio::guestmem::GuestMem<'static>) {
    let mut d = VsockDevice::new(vs::DEFAULT_HOST_CID, RAM_LEN as u64);
    let m = host::ram_with(RAM_LEN);
    host::program_bars(&mut d);
    host::negotiate_mask(
        &mut d,
        (crate::vmm_virtio::pci::VIRTIO_F_INDIRECT_DESC
            | crate::vmm_virtio::pci::VIRTIO_F_EVENT_IDX) as u32,
        (crate::vmm_virtio::pci::VIRTIO_F_VERSION_1 >> 32) as u32,
    );
    host::enable_queue(&mut d, 0, QMAX, G0).unwrap();
    host::enable_queue(&mut d, 1, QMAX, G1).unwrap();
    host::enable_queue(&mut d, 2, QMAX, G2).unwrap();
    (d, m)
}

/// Compact `VsockError` name for verdict lines.
fn err_name(e: vs::VsockError) -> String {
    format!("{e:?}")
}

/// The corpus verdict for one case.
pub fn run(input: &[u8]) -> String {
    let (mut d, mut m) = arm();
    let mut ep = AcceptAll;
    let mut scratch: [Option<ValidatedDesc>; QMAX as usize] = [None; QMAX as usize];
    let mut v = Vec::new();
    let mut cur = 0usize;
    let mut n = 0u16;
    let mut qn = [0u16; 3]; // per-queue avail cursors
    while cur + 5 <= input.len() && n < 24 {
        let q = match input[cur] {
            0 => vs::Q_RX,
            1 => vs::Q_TX,
            2 => vs::Q_EVENT,
            _ => vs::Q_TX,
        };
        let split = input[cur + 1] as usize;
        let fl = input[cur + 2];
        let len = u16::from_le_bytes([input[cur + 3], input[cur + 4]]) as usize;
        cur += 5;
        if cur + len > input.len() {
            v.push(format!("pkt{n}:tail-short"));
            break;
        }
        let payload = &input[cur..cur + len];
        cur += len;
        let g = geom(q);
        // Lay the packet bytes at BUF and chain descs at 0/1 (or just 0).
        // RX/EVENT legs are device-writable (VIRTQ_DESC_F_WRITE = 0x2);
        // TX legs are read-only or `TxDescWritable` fires. NEXT = 0x1,
        // INDIRECT = 0x4. `fl` bit0 inverts the direction bit; `fl`
        // bit1 routes the chain through an indirect shell at ITAB.
        let mut flags: u16 = if q == vs::Q_TX { 0 } else { 0x2 };
        if fl & 0x01 != 0 {
            flags ^= 0x2;
        }
        m.copy_in(BUF, payload).unwrap();
        let head: u16 = 0;
        let (a_len, b_len) = if split > 0 && split < payload.len() {
            (split as u32, (payload.len() - split) as u32)
        } else {
            (payload.len() as u32, 0u32)
        };
        if fl & 0x02 != 0 {
            // Indirect shell: outer desc names ITAB; entries carry
            // the payload legs. Two entries always (b_len may be 0).
            let itab_n: u32 = if b_len > 0 { 2 } else { 1 };
            put_gdesc(&mut m, g, 0, host::ITAB, itab_n * 16, 0x4, 0);
            put_desc(&mut m, host::ITAB, 0, BUF, a_len, if b_len > 0 { flags | 0x1 } else { flags }, if b_len > 0 { 1 } else { 0 });
            if b_len > 0 {
                put_desc(&mut m, host::ITAB, 1, BUF + a_len as u64, b_len, flags, 0);
            }
        } else if b_len > 0 {
            put_gdesc(&mut m, g, 0, BUF, a_len, flags | 0x1, 1);
            put_gdesc(&mut m, g, 1, BUF + a_len as u64, b_len, flags, 0);
        } else {
            put_gdesc(&mut m, g, 0, BUF, a_len, flags, 0);
        }
        post_avail(&mut m, g, qn[q as usize] % QMAX, head, qn[q as usize] + 1);
        let gpa = d.pci().queue_notify_gpa(q);
        match d.service_doorbell(&mut m, gpa, &mut ep, &mut scratch) {
            Ok(out) => v.push(format!(
                "pkt{n}:q{q}:ok:ch{}:cmp{}:nj{}:nr{}",
                out.chains,
                out.completed,
                out.n_injects,
                d.pci().needs_reset() as u8
            )),
            Err(e) => v.push(format!("pkt{n}:q{q}:err:{}:nr{}", err_name(e), d.pci().needs_reset() as u8)),
        }
        qn[q as usize] += 1;
        n += 1;
        scratch.iter_mut().for_each(|s| *s = None);
    }
    if n == 0 {
        v.push("empty".into());
    }
    v.join(";")
}

/// Replay the committed corpus against `expected.txt`.
pub fn run_corpus() -> corpus::Report {
    corpus::replay("vsock-frames", run)
}

/// A 44-byte STREAM header word-packed the wire's way.
fn hdr(dst_cid: u64, src_cid: u64, dst_port: u32, src_port: u32, len: u32, ty: u16, op: u16, flags: u32, buf_alloc: u32, fwd_cnt: u32) -> [u8; 44] {
    let mut h = [0u8; 44];
    h[0..8].copy_from_slice(&src_cid.to_le_bytes());
    h[8..16].copy_from_slice(&dst_cid.to_le_bytes());
    h[16..20].copy_from_slice(&src_port.to_le_bytes());
    h[20..24].copy_from_slice(&dst_port.to_le_bytes());
    h[24..28].copy_from_slice(&len.to_le_bytes());
    h[28..30].copy_from_slice(&ty.to_le_bytes());
    h[30..32].copy_from_slice(&op.to_le_bytes());
    h[32..36].copy_from_slice(&flags.to_le_bytes());
    h[36..40].copy_from_slice(&buf_alloc.to_le_bytes());
    h[40..44].copy_from_slice(&fwd_cnt.to_le_bytes());
    h
}

/// Canonical connect-then-traffic sequence the mutation leg corrupts:
/// REQUEST, RW(len=8+payload), CREDIT_REQUEST, SHUTDOWN{both}, RST —
/// the pinned conn lifecycle shape from r31_4.
fn valid_seq(r: &mut SplitMix64) -> Vec<u8> {
    let sp = r.bounded(1025, 0xFFFF) as u32;
    let mut out = Vec::new();
    let mut push = |q: u8, split: u8, p: &[u8]| {
        out.push(q);
        out.push(split);
        out.push(0u8); // fl
        out.extend_from_slice(&(p.len() as u16).to_le_bytes());
        out.extend_from_slice(p);
    };
    push(1, 0, &hdr(2, VSOCK_GUEST_CID, 1024, sp, 0, 1, vs::VIRTIO_VSOCK_OP_REQUEST, 0, 0, 0));
    let mut rw = hdr(2, VSOCK_GUEST_CID, 1024, sp, 8, 1, vs::VIRTIO_VSOCK_OP_RW, 0, 0, 0).to_vec();
    rw.extend_from_slice(&[0xAA; 8]); // RW len=8 + 8 payload bytes
    push(1, 40, &rw);
    push(1, 0, &hdr(2, VSOCK_GUEST_CID, 1024, sp, 0, 1, vs::VIRTIO_VSOCK_OP_CREDIT_REQUEST, 0, 0, 0));
    push(1, 0, &hdr(2, VSOCK_GUEST_CID, 1024, sp, 0, 1, vs::VIRTIO_VSOCK_OP_SHUTDOWN, 3, 0, 0));
    push(1, 0, &hdr(2, VSOCK_GUEST_CID, 1024, sp, 0, 1, vs::VIRTIO_VSOCK_OP_RST, 0, 0, 0));
    out
}

/// Seeded legs. Returns `(cases, packets, err_verdicts)`.
pub fn sweep(seed: u64, iters: u64) -> (u64, u64, u64) {
    let mut r = SplitMix64::new(seed);
    let mut cases = 0u64;
    let mut pkts = 0u64;
    let mut errs = 0u64;
    for i in 0..iters {
        let bytes = match i % 3 {
            0 => {
                // frame_decode transfer: 1..=2 packet records of
                // 1–128 B random payloads.
                let nrec = r.bounded(1, 2) as usize;
                let mut b = Vec::new();
                for _ in 0..nrec {
                    let n = r.bounded(1, 128) as usize;
                    let mut p = vec![0u8; n];
                    r.fill_bytes(&mut p);
                    b.push(r.bounded(0, 3) as u8);
                    b.push(if n > 8 { r.bounded(0, n as u64) as u8 } else { 0 });
                    b.push((r.bounded(0, 3) as u8) & 0x3); // fl: invert-write / indirect legs
                    b.extend_from_slice(&(n as u16).to_le_bytes());
                    b.extend_from_slice(&p);
                }
                b
            }
            1 => {
                // valid_seq then header-field corruption.
                let mut b = valid_seq(&mut r);
                for wi in 0..b.len() {
                    if r.bounded(0, 24) == 0 {
                        b[wi] = r.next_u64() as u8;
                    }
                }
                b
            }
            _ => {
                // Field-policy fuzz: well-shaped headers, wild fields.
                let mut b = Vec::new();
                let nrec = r.bounded(1, 4) as usize;
                for _ in 0..nrec {
                    let h = hdr(
                        r.bounded(0, 4),
                        r.bounded(0, 4),
                        r.bounded(0, 0xFFFF) as u32,
                        r.bounded(0, 0xFFFF) as u32,
                        r.bounded(0, 9000) as u32,
                        r.bounded(0, 3) as u16,
                        r.bounded(0, 8) as u16,
                        r.next_u64() as u32,
                        r.next_u64() as u32,
                        r.next_u64() as u32,
                    );
                    let pay_n = r.bounded(0, 96) as usize;
                    let mut p = h.to_vec();
                    let mut t = vec![0u8; pay_n];
                    r.fill_bytes(&mut t);
                    p.extend_from_slice(&t);
                    b.push(1u8);
                    b.push(0u8);
                    b.push(0u8);
                    b.extend_from_slice(&(p.len() as u16).to_le_bytes());
                    b.extend_from_slice(&p);
                }
                b
            }
        };
        let v = run(&bytes);
        cases += 1;
        pkts += v.matches("pkt").count() as u64;
        if v.contains(":err:") {
            errs += 1;
        }
    }
    (cases, pkts, errs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpus_replays_verbatim() {
        let rep = run_corpus();
        for (name, got, want) in &rep.mismatches {
            eprintln!("[vsock-frames] MISMATCH {name}: got `{got}` want `{want}`");
        }
        for name in &rep.unexpected {
            eprintln!("[vsock-frames] case without expected line: {name}");
        }
        assert!(rep.mismatches.is_empty(), "vsock-frames corpus mismatches");
        assert!(rep.unexpected.is_empty(), "vsock-frames corpus coverage holes");
        assert!(
            rep.orphans.is_empty(),
            "vsock-frames expected rows naming no case"
        );
        assert!(!rep.rows.is_empty(), "vsock-frames corpus is empty");
    }

    #[test]
    fn seeded_sweep_green() {
        let (cases, pkts, errs) = sweep(0x1234_5678_9ABC_DEF0, 5_000);
        assert_eq!(cases, 5_000);
        assert!(pkts > 0, "sweep must service packets");
        assert!(errs > 0, "sweep must exercise error paths");
    }
}
