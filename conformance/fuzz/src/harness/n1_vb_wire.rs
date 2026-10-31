//! Harness 2 — **N1 net-provider surface**.
//!
//! Disposition (recorded in `README.md` + the 39.3 ledger row): the
//! N1 frame-service contract (`shared/src/n1_contract.rs`, the
//! HELLO/TX_FRAME/RX_FRAME/LINK/ERR wire the Linux net provider
//! publishes) is roadmap Phase-34's 34-K1 K-gated milestone —
//! unimplemented at this base, so no dedicated N1 parser exists to
//! drive. The surviving wire surface the net provider rides is the
//! VB1 export channel (`shared/src/vbridge_contract.rs`,
//! `VB_FUNC_CLASS_NET`) with its session/connector machines in
//! `vmm_smoke/src/vb1/` — that is what this harness fuzzes. A
//! dedicated N1 parser harness lands whenever N1 does.
//!
//! Surfaces driven:
//! - `codec::try_decode` — the byte-stream frame decoder
//!   (`Need`/`Frame`/`Fatal` totality over arbitrary input).
//! - `contract::{decode_header, validate_frame, negotiate_version,
//!   negotiate_features}` — header parse + the closed v1 op/class/
//!   ERR spaces + HELLO negotiation corners.
//! - `session::Session::feed_bytes` + `connector::Connector::
//!   feed_bytes` — both wire-end machines over hostile byte streams,
//!   events drained through `poll_event`.
//!
//! **Input encoding**: raw byte stream fed verbatim through all four
//! legs; the first 16 bytes additionally decode as a `VbHeader`.
//!
//! **guest_control transfers**: `frame_decode` (1–256 B random
//! strings → totality) and `payload_decode` (valid frame sequences —
//! HELLO/EXPORT{net}/ATTACH/FUNC_REQ — then field mutation across all
//! decoders) land in `sweep`.

use crate::corpus;
use crate::prng::SplitMix64;
use crate::vmm_vb1::codec::{self, Decode, Event, FeedReport};
use crate::vmm_vb1::{connector::Connector, contract, session::Session};

/// Compact event name for verdict lines.
fn ev_name(e: Event) -> String {
    match e {
        Event::HelloDone { epoch } => format!("HelloDone:{epoch}"),
        Event::SessionOpen { epoch, features } => format!("SessionOpen:{epoch}:{features}"),
        Event::Exported { export_id } => format!("Exported:{export_id}"),
        Event::Attached { fh, export_id } => format!("Attached:{fh}:{export_id}"),
        Event::Detached { fh } => format!("Detached:{fh}"),
        Event::FuncReq { fh, func_op, tag } => format!("FuncReq:{fh}:{func_op}:{tag}"),
        Event::FuncResp { fh, status, body_len } => format!("FuncResp:{fh}:{status}:{body_len}"),
        Event::Pong { nonce } => format!("Pong:{nonce}"),
        Event::Err { code, orig_class, orig_op, tag } => {
            format!("Err:{code}:{orig_class}:{orig_op}:{tag}")
        }
        Event::Bye { reason } => format!("Bye:{reason}"),
        Event::Closed => "Closed".into(),
    }
}

fn rep_name(r: FeedReport) -> String {
    format!(
        "f{}:e{}:c{}:d{}",
        r.frames, r.emitted, r.closed as u8, r.tx_dropped
    )
}

/// The corpus verdict for one case.
pub fn run(input: &[u8]) -> String {
    let mut v = Vec::new();

    // Leg 1 — the wire decoder itself, streamed.
    let mut off = 0usize;
    let mut frames = 0usize;
    while off < input.len() && frames < 32 {
        match codec::try_decode(&input[off..]) {
            Decode::Need(n) => {
                v.push(format!("dec:need:{n}"));
                break;
            }
            Decode::Fatal(code) => {
                v.push(format!("dec:fatal:{code}"));
                break;
            }
            Decode::Frame { consumed, hdr } => {
                let verdict = match contract::validate_frame(&hdr) {
                    Ok(()) => "ok".to_string(),
                    Err(c) => format!("err:{c}"),
                };
                v.push(format!(
                    "dec:frame:{}:{}:{}:{}",
                    hdr.class, hdr.op, hdr.len, verdict
                ));
                off += consumed;
                frames += 1;
            }
        }
    }
    if frames == 32 {
        v.push("dec:cap".into());
    }

    // Leg 2 — the accepter machine fed the same bytes.
    let mut s = Session::new(1);
    let srep = s.feed_bytes(input);
    v.push(format!("sess:{}", rep_name(srep)));
    while let Some(e) = s.poll_event() {
        v.push(format!("s-ev:{}", ev_name(e)));
    }

    // Leg 3 — the connector machine, driven through `connect` (HELLO,
    // mints tag1) and `send_export` (mints tag2) first so response-
    // class frames can resolve live in-flight tags; then the same
    // bytes. A `Connecting`-state frame still reports BAD_STATE, which
    // the corpus covers via the emit-less connector rows.
    let mut c = Connector::new();
    let _ = c.connect(1, 1, 0);
    let _ = c.send_export(contract::VB_FUNC_CLASS_NET, b"net");
    let crep = c.feed_bytes(input);
    v.push(format!("conn:{}", rep_name(crep)));
    while let Some(e) = c.poll_event() {
        v.push(format!("c-ev:{}", ev_name(e)));
    }

    // Leg 4 — header contract on the first 16 bytes + negotiation.
    if input.len() >= contract::VB_HDR_LEN {
        let h: &[u8; contract::VB_HDR_LEN] = input[..contract::VB_HDR_LEN].try_into().unwrap();
        match contract::decode_header(h) {
            Ok(hdr) => v.push(format!(
                "hdr:{}:{}:{}:{}",
                hdr.len, hdr.class, hdr.op, hdr.tag
            )),
            Err(code) => v.push(format!("hdr:err:{code}")),
        }
    } else {
        v.push("hdr:short".into());
    }

    v.join(";")
}

/// Replay the committed corpus against `expected.txt`.
pub fn run_corpus() -> corpus::Report {
    corpus::replay("n1-vb-wire", run)
}

/// Build a wire stream of valid frames (the connector's emit shape):
/// HELLO, EXPORT{func_class, "net"}, ATTACH{fh}, FUNC_REQ{fh, op}.
fn frame(class: u16, op: u16, tag: u32, payload: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(16 + payload.len());
    b.extend_from_slice(&contract::VB_MAGIC.to_le_bytes());
    b.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    b.extend_from_slice(&class.to_le_bytes());
    b.extend_from_slice(&op.to_le_bytes());
    b.extend_from_slice(&tag.to_le_bytes());
    b.extend_from_slice(payload);
    b
}

/// A canonical valid C-side stream the mutation leg corrupts:
/// HELLO, EXPORT{net}, ATTACH, FUNC_REQ — the net-provider announce
/// the N1 milestone rides.
fn valid_stream(r: &mut SplitMix64) -> Vec<u8> {
    let mut b = Vec::new();
    let mut hello = Vec::new();
    hello.extend_from_slice(&1u16.to_le_bytes()); // vmin
    hello.extend_from_slice(&1u16.to_le_bytes()); // vmax
    hello.extend_from_slice(&0u32.to_le_bytes()); // features
    b.extend_from_slice(&frame(contract::VB_CLASS_CTL, contract::VB_OP_HELLO, 1, &hello));

    let mut export = Vec::new();
    export.extend_from_slice(&contract::VB_FUNC_CLASS_NET.to_le_bytes());
    export.extend_from_slice(&3u16.to_le_bytes()); // name len
    export.extend_from_slice(b"net");
    b.extend_from_slice(&frame(contract::VB_CLASS_CTL, contract::VB_OP_EXPORT, 2, &export));

    let fh = r.bounded(1, 4) as u32;
    b.extend_from_slice(&frame(
        contract::VB_CLASS_CTL,
        contract::VB_OP_ATTACH,
        3,
        &fh.to_le_bytes(),
    ));

    let mut req = Vec::new();
    req.extend_from_slice(&fh.to_le_bytes());
    req.extend_from_slice(&1u32.to_le_bytes()); // func_op
    req.extend_from_slice(&[0xAB; 8]);
    b.extend_from_slice(&frame(
        contract::VB_CLASS_FUNC,
        contract::VB_OP_FUNC_REQ,
        4,
        &req,
    ));
    b
}

/// Seeded legs. Returns `(cases, frames_decoded, sessions_closed)`.
pub fn sweep(seed: u64, iters: u64) -> (u64, u64, u64) {
    let mut r = SplitMix64::new(seed);
    let mut cases = 0u64;
    let mut frames = 0u64;
    let mut closed = 0u64;
    for i in 0..iters {
        let bytes = match i % 3 {
            0 => {
                let n = r.bounded(1, 256) as usize;
                let mut b = vec![0u8; n];
                r.fill_bytes(&mut b);
                b
            }
            1 => {
                let mut b = valid_stream(&mut r);
                for wi in 0..b.len() {
                    if r.bounded(0, 15) == 0 {
                        b[wi] = match r.bounded(0, 4) {
                            0 => 0,
                            1 => 0xFF,
                            2 => b"VB1\0"[wi % 4],
                            _ => r.next_u64() as u8,
                        };
                    }
                }
                b
            }
            _ => {
                // Frame-shape fuzz: magic-ish prefix + fuzzed header fields.
                let mut b = Vec::new();
                b.extend_from_slice(&contract::VB_MAGIC.to_le_bytes());
                b.extend_from_slice(&(r.next_u64() as u32).to_le_bytes()); // len
                b.extend_from_slice(&(r.bounded(0, 4) as u16).to_le_bytes()); // class
                b.extend_from_slice(&(r.bounded(0, 0x12) as u16).to_le_bytes()); // op
                b.extend_from_slice(&(r.next_u64() as u32).to_le_bytes()); // tag
                let n = r.bounded(0, 64) as usize;
                let mut tail = vec![0u8; n];
                r.fill_bytes(&mut tail);
                b.extend_from_slice(&tail);
                b
            }
        };
        let mut s = Session::new(1);
        let rep = s.feed_bytes(&bytes);
        frames += u64::from(rep.frames);
        closed += rep.closed as u64;
        cases += 1;
        // The raw stream also rides the decoder itself.
        let _ = run(&bytes);
    }
    (cases, frames, closed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpus_replays_verbatim() {
        let rep = run_corpus();
        for (name, got, want) in &rep.mismatches {
            eprintln!("[n1-vb-wire] MISMATCH {name}: got `{got}` want `{want}`");
        }
        for name in &rep.unexpected {
            eprintln!("[n1-vb-wire] case without expected line: {name}");
        }
        assert!(rep.mismatches.is_empty(), "n1-vb-wire corpus mismatches");
        assert!(rep.unexpected.is_empty(), "n1-vb-wire corpus coverage holes");
        assert!(
            rep.orphans.is_empty(),
            "n1-vb-wire expected rows naming no case"
        );
        assert!(!rep.rows.is_empty(), "n1-vb-wire corpus is empty");
    }

    #[test]
    fn seeded_sweep_green() {
        let (cases, frames, _closed) = sweep(0x1234_5678_9ABC_DEF0, 20_000);
        assert_eq!(cases, 20_000);
        assert!(frames > 0, "sweep must decode frames");
    }
}
