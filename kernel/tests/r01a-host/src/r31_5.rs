//! Phase 31.5 (p31/5-vb1): the VB1 codec harness — the `vmm`-side
//! session machine + mirrored connector double in `vmm_smoke/src/vb1/`
//! mounted verbatim over the frozen `shared/src/vbridge_contract.rs`
//! (P31-R7; evidence class H only, K legs parked).
//!
//! Pins (plan 31.5 row):
//!
//! * **Value-level pins (the 30-rev N8 discharge)** — every op's
//!   numeric code and `op_min_payload` asserted literal against the
//!   consts; the binding/bounds consts literal; the closed ERR space
//!   1..=11 literal; the doc §5 table's hex codes + min-payload column
//!   tied to the consts; the direction/request-class shape tables.
//!   r30_4 bound the token sets; this binds the numbers.
//! * **Session-state legality matrix** — pre-HELLO traffic, second
//!   HELLO, post-BYE ops, direction violations → the named ERR codes;
//!   §6's "response-class violations close, ERRs never answer ERRs".
//! * **Tag rules** — tag 0 / reused in-flight / unmatched response →
//!   MALFORMED / BAD_STATE / REQ_UNKNOWN; the `VB_MAX_INFLIGHT` window
//!   enforced inbound and outbound.
//! * **Round-trip** — a full HELLO→EXPORT→ATTACH→FUNC_REQ→DETACH→BYE
//!   conversation over the in-process byte pipe, every emitted frame
//!   decoded and checked field-by-field.
//! * **Epoch** — HELLO_ACK carries the bumped counter; stale-epoch
//!   artifacts (dead ids, non-advancing HELLO_ACK) draw typed ERRs;
//!   teardown abandoning in-flight requests surfaces `VB_ERR_FAULT`.
//! * **Deterministic fuzz** — seeded PRNG byte streams through
//!   decode+session, ≥10⁶ iterations per leg, every outcome typed.

#[cfg(test)]
mod tests {
    use crate::vbridge_contract as vb;
    use crate::vmm_vb1 as vb1;
    use std::collections::BTreeMap;
    use vb1::codec::{
        dir_legal, flow, response_op, try_decode, Decode, Event, FeedReport, Flow, Role, TagTable,
    };
    use vb1::connector::{CState, Connector};
    use vb1::contract as vb2;
    use vb1::pipe::{Wire, Q};
    use vb1::session::{AState, Accepter, Session};

    const WIRE: usize = 8192;

    // ── Wire helpers ────────────────────────────────────────────────

    /// Build a wire frame: header + payload bytes.
    fn wframe(class: u16, op: u16, tag: u32, payload: &[u8]) -> Vec<u8> {
        let h = vb::VbHeader {
            len: payload.len() as u32,
            class,
            op,
            tag,
        };
        let mut v = vb::encode_header(&h).to_vec();
        v.extend_from_slice(payload);
        v
    }

    /// Feed bytes into the accepter; return (report, emitted bytes).
    fn feed(s: &mut Session, bytes: &[u8]) -> (FeedReport, Vec<u8>) {
        let mut rx: Q<WIRE> = Q::new();
        let mut tx: Q<WIRE> = Q::new();
        let _ = rx.push(bytes);
        let rep = s.feed_wire(&mut rx, &mut tx);
        (rep, tx.as_slice().to_vec())
    }

    /// Feed bytes into the connector double.
    fn feedc(c: &mut Connector, bytes: &[u8]) -> (FeedReport, Vec<u8>) {
        let mut rx: Q<WIRE> = Q::new();
        let mut tx: Q<WIRE> = Q::new();
        let _ = rx.push(bytes);
        let rep = c.feed_wire(&mut rx, &mut tx);
        (rep, tx.as_slice().to_vec())
    }

    /// Decode every frame in an emitted byte stream (headers are the
    /// vb1 mount's own contract type — same file, distinct instance).
    fn parse_all(bytes: &[u8]) -> Vec<(vb2::VbHeader, Vec<u8>)> {
        let mut out = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            match try_decode(rest) {
                Decode::Frame { consumed, hdr } => {
                    out.push((hdr, rest[vb::VB_HDR_LEN..consumed].to_vec()));
                    rest = &rest[consumed..];
                }
                other => panic!("emitted bytes must re-decode to whole frames: {other:?}"),
            }
        }
        out
    }

    /// Assert the emitted stream is exactly one ERR with `code`,
    /// echoing (`orig_class`, `orig_op`, `tag`).
    fn expect_err(out: &[u8], code: u32, orig_class: u16, orig_op: u16, tag: u32) {
        let fr = parse_all(out);
        assert_eq!(fr.len(), 1, "expected exactly one emitted frame");
        let (h, p) = &fr[0];
        assert_eq!(h.class, vb::VB_CLASS_CTL);
        assert_eq!(h.op, vb::VB_OP_ERR);
        assert_eq!(h.tag, tag, "ERR echoes the violating frame's tag");
        assert_eq!(u32::from_le_bytes(p[0..4].try_into().unwrap()), code);
        assert_eq!(u16::from_le_bytes(p[4..6].try_into().unwrap()), orig_class);
        assert_eq!(u16::from_le_bytes(p[6..8].try_into().unwrap()), orig_op);
    }

    /// Drain a machine's event ring (events are FIFO — the asserted
    /// one rarely sits first).
    fn drain(s: &mut Session) -> Vec<Event> {
        let mut v = Vec::new();
        while let Some(e) = s.poll_event() {
            v.push(e);
        }
        v
    }
    fn drainc(c: &mut Connector) -> Vec<Event> {
        let mut v = Vec::new();
        while let Some(e) = c.poll_event() {
            v.push(e);
        }
        v
    }

    /// Drive a fresh accepter to OPEN via a scripted HELLO; returns the
    /// HELLO_ACK's (version, epoch).
    fn open_session(s: &mut Session) -> (u16, u32) {
        let hello = wframe(
            vb::VB_CLASS_CTL,
            vb::VB_OP_HELLO,
            1,
            &[1, 0, 1, 0, 0, 0, 0, 0],
        );
        let (rep, out) = feed(s, &hello);
        assert!(!rep.closed);
        let fr = parse_all(&out);
        assert_eq!(fr.len(), 1);
        let (h, p) = &fr[0];
        assert_eq!(h.op, vb::VB_OP_HELLO_ACK);
        assert_eq!(h.tag, 1, "HELLO_ACK echoes the HELLO tag");
        assert_eq!(
            u16::from_le_bytes(p[2..4].try_into().unwrap()),
            0,
            "HELLO_ACK.reserved is 0"
        );
        assert_eq!(s.state(), AState::Open);
        (
            u16::from_le_bytes(p[0..2].try_into().unwrap()),
            u32::from_le_bytes(p[8..12].try_into().unwrap()),
        )
    }

    /// Scripted full handshake over a Wire: connector HELLO → open.
    /// Returns the epoch the HELLO_ACK carried.
    fn open_wire(a: &mut Session, c: &mut Connector, w: &mut Wire<WIRE>) -> u32 {
        c.connect(vb::VB_VERSION_MIN, vb::VB_VERSION_MAX, 0)
            .unwrap()
            .write_to(&mut w.c_out);
        w.pump(a, c);
        assert_eq!(c.state(), CState::Open);
        assert_eq!(a.state(), AState::Open);
        c.epoch()
    }

    /// Export `name` from the connector and attach from the accepter;
    /// returns (export_id, fh) — the live pair FUNC_REQ rides on.
    fn attach_live(
        a: &mut Session,
        c: &mut Connector,
        w: &mut Wire<WIRE>,
        name: &[u8],
    ) -> (u32, u32) {
        c.send_export(vb::VB_FUNC_CLASS_BLK, name)
            .unwrap()
            .write_to(&mut w.c_out);
        w.pump(a, c);
        let export_id = c.export_acked(name).unwrap();
        a.send_attach(export_id).unwrap().write_to(&mut w.a_out);
        w.pump(a, c);
        let fh = drain(a)
            .into_iter()
            .find_map(|e| match e {
                Event::Attached { fh, export_id: e } if e == export_id => Some(fh),
                _ => None,
            })
            .expect("ATTACH_ACK surfaced Attached");
        assert!(a.fh_live(fh) && c.fh_live(fh));
        (export_id, fh)
    }

    // ══ A. Value-level pins — the N8 discharge ═══════════════════════

    /// Every op's numeric code and min-payload asserted *literal*
    /// against the consts — the values the contract text tables, not
    /// just the token set (30-rev N8). Per-class op spaces:
    /// CTL ops are 0x0001..=0x000D, FUNC ops 0x0001..=0x0002.
    #[test]
    fn op_codes_and_min_payloads_are_literal() {
        // The doc §5 table, as (const, literal code, literal min).
        let ctl: &[(u16, u16, u32)] = &[
            (vb::VB_OP_HELLO, 0x0001, 8),
            (vb::VB_OP_HELLO_ACK, 0x0002, 12),
            (vb::VB_OP_EXPORT, 0x0003, 4),
            (vb::VB_OP_EXPORT_ACK, 0x0004, 4),
            (vb::VB_OP_ATTACH, 0x0005, 4),
            (vb::VB_OP_ATTACH_ACK, 0x0006, 4),
            (vb::VB_OP_DETACH, 0x0007, 4),
            (vb::VB_OP_DETACH_ACK, 0x0008, 0),
            (vb::VB_OP_BYE, 0x0009, 4),
            (vb::VB_OP_BYE_ACK, 0x000A, 0),
            (vb::VB_OP_ERR, 0x000B, 8),
            (vb::VB_OP_PING, 0x000C, 8),
            (vb::VB_OP_PONG, 0x000D, 8),
        ];
        let func: &[(u16, u16, u32)] = &[
            (vb::VB_OP_FUNC_REQ, 0x0001, 8),
            (vb::VB_OP_FUNC_RESP, 0x0002, 8),
        ];
        for &(konst, lit, min) in ctl {
            assert_eq!(konst, lit, "op value drifted");
            assert_eq!(
                vb::op_min_payload(vb::VB_CLASS_CTL, konst),
                Some(min),
                "op_min_payload drifted for op {lit:#06x}"
            );
            assert!(vb::VB_OPS_V1.contains(&(vb::VB_CLASS_CTL, konst)));
        }
        for &(konst, lit, min) in func {
            assert_eq!(konst, lit);
            assert_eq!(vb::op_min_payload(vb::VB_CLASS_FUNC, konst), Some(min),);
            assert!(vb::VB_OPS_V1.contains(&(vb::VB_CLASS_FUNC, konst)));
        }
        assert_eq!(vb::VB_OPS_V1.len(), 15, "closed v1 table: 13 CTL + 2 FUNC");
        // Holes are holes: op 0 and past-the-end are undefined per class.
        for op in [0u16, 0x000E, 0xFFFF] {
            assert_eq!(vb::op_min_payload(vb::VB_CLASS_CTL, op), None);
        }
        for op in [0u16, 0x0003, 0xFFFF] {
            assert_eq!(vb::op_min_payload(vb::VB_CLASS_FUNC, op), None);
        }
        // The verbatim-mounted copy agrees (same file, both ends).
        for &(class, op) in vb::VB_OPS_V1 {
            assert_eq!(
                vb::op_min_payload(class, op),
                vb2::op_min_payload(class, op),
                "the vb1 mount must be the same consts file"
            );
        }
    }

    /// Binding + bound consts asserted literal.
    #[test]
    fn binding_and_bound_consts_literal() {
        assert_eq!(vb::VB_MAGIC, u32::from_le_bytes(*b"VB1\0"));
        assert_eq!(vb::VB_VERSION, 1);
        assert_eq!(vb::VB_VERSION_MIN, 1);
        assert_eq!(vb::VB_VERSION_MAX, 1);
        assert_eq!(vb::VB_FEATURES_V1, 0);
        assert_eq!(vb::VB_HDR_LEN, 16);
        assert_eq!(vb::VB_MAX_PAYLOAD, 64 * 1024);
        assert_eq!(vb::VB_MAX_FRAME, 16 + 64 * 1024);
        assert_eq!(vb::VB_NAME_MAX, 32);
        assert_eq!(vb::VB_ERR_DETAIL_MAX, 256);
        assert_eq!(vb::VB_MAX_INFLIGHT, 64);
        assert_eq!(vb::VB_TAG_NONE, 0);
        assert_eq!(vb::VB_CLASS_CTL, 0);
        assert_eq!(vb::VB_CLASS_FUNC, 1);
        assert_eq!(vb::VB_FUNC_CLASS_BLK, 1);
        assert_eq!(vb::VB_FUNC_CLASS_NET, 2);
        assert_eq!(vb::VB_BYE_SHUTDOWN, 0);
        assert_eq!(vb::VB_BYE_RESET, 1);
        assert_eq!(vb::VB_VSOCK_PORT, 1024);
        assert_eq!(vb::VB_VSOCK_HOST_CID, 2);
        assert_eq!(vb::VB_VSOCK_GUEST_CID, 3);
    }

    /// The closed ERR taxonomy is literal, contiguous, total: codes
    /// exactly 1..=VB_ERR_COUNT.
    #[test]
    fn err_space_closed_and_literal() {
        assert_eq!(vb::VB_ERR_MALFORMED, 1);
        assert_eq!(vb::VB_ERR_UNSUPPORTED_VERSION, 2);
        assert_eq!(vb::VB_ERR_UNKNOWN_CLASS, 3);
        assert_eq!(vb::VB_ERR_UNKNOWN_OP, 4);
        assert_eq!(vb::VB_ERR_BAD_STATE, 5);
        assert_eq!(vb::VB_ERR_OVERSIZE, 6);
        assert_eq!(vb::VB_ERR_FUNCTION_UNKNOWN, 7);
        assert_eq!(vb::VB_ERR_FUNCTION_BUSY, 8);
        assert_eq!(vb::VB_ERR_REQ_UNKNOWN, 9);
        assert_eq!(vb::VB_ERR_INFLIGHT_FULL, 10);
        assert_eq!(vb::VB_ERR_FAULT, 11);
        assert_eq!(vb::VB_ERR_COUNT, 11);
    }

    /// The doc §5 table's hex codes and min-payload column match the
    /// consts — contract text and consts cannot drift (each row's
    /// `(0xNNNN)` and `| min |` cell are read back out of the doc).
    #[test]
    fn doc_op_table_values_match_consts() {
        let doc = crate::source_pins::read_anchor("kernel/docs/VBRIDGE-CONTRACT.md");
        let rows: &[(&str, u16, u32)] = &[
            ("VB_OP_HELLO", vb::VB_OP_HELLO, 8),
            ("VB_OP_HELLO_ACK", vb::VB_OP_HELLO_ACK, 12),
            ("VB_OP_EXPORT", vb::VB_OP_EXPORT, 4),
            ("VB_OP_EXPORT_ACK", vb::VB_OP_EXPORT_ACK, 4),
            ("VB_OP_ATTACH", vb::VB_OP_ATTACH, 4),
            ("VB_OP_ATTACH_ACK", vb::VB_OP_ATTACH_ACK, 4),
            ("VB_OP_DETACH", vb::VB_OP_DETACH, 4),
            ("VB_OP_DETACH_ACK", vb::VB_OP_DETACH_ACK, 0),
            ("VB_OP_BYE", vb::VB_OP_BYE, 4),
            ("VB_OP_BYE_ACK", vb::VB_OP_BYE_ACK, 0),
            ("VB_OP_ERR", vb::VB_OP_ERR, 8),
            ("VB_OP_PING", vb::VB_OP_PING, 8),
            ("VB_OP_PONG", vb::VB_OP_PONG, 8),
            ("VB_OP_FUNC_REQ", vb::VB_OP_FUNC_REQ, 8),
            ("VB_OP_FUNC_RESP", vb::VB_OP_FUNC_RESP, 8),
        ];
        for &(name, code, min) in rows {
            let line = doc
                .lines()
                .find(|l| l.contains(&format!("`{name}` (0x{code:04X})")))
                .unwrap_or_else(|| panic!("doc §5 row for {name} at {code:#06x} missing"));
            assert!(
                line.contains(&format!("| {min} |")),
                "doc §5 row for {name} must carry min payload {min}"
            );
        }
    }

    /// The §5 direction + answered-by columns as machine tables:
    /// `flow`, `dir_legal`, `response_op` reproduce the contract's
    /// classification for all 15 ops.
    #[test]
    fn op_shape_tables_match_contract() {
        // (op, class, request?, inbound-legal at A, at C, answer op).
        let rows: &[(u16, u16, bool, bool, bool, u16)] = &[
            (
                vb::VB_OP_HELLO,
                vb::VB_CLASS_CTL,
                true,
                true,
                false,
                vb::VB_OP_HELLO_ACK,
            ),
            (vb::VB_OP_HELLO_ACK, vb::VB_CLASS_CTL, false, false, true, 0),
            (
                vb::VB_OP_EXPORT,
                vb::VB_CLASS_CTL,
                true,
                true,
                false,
                vb::VB_OP_EXPORT_ACK,
            ),
            (
                vb::VB_OP_EXPORT_ACK,
                vb::VB_CLASS_CTL,
                false,
                false,
                true,
                0,
            ),
            (
                vb::VB_OP_ATTACH,
                vb::VB_CLASS_CTL,
                true,
                false,
                true,
                vb::VB_OP_ATTACH_ACK,
            ),
            (
                vb::VB_OP_ATTACH_ACK,
                vb::VB_CLASS_CTL,
                false,
                true,
                false,
                0,
            ),
            (
                vb::VB_OP_DETACH,
                vb::VB_CLASS_CTL,
                true,
                true,
                true,
                vb::VB_OP_DETACH_ACK,
            ),
            (vb::VB_OP_DETACH_ACK, vb::VB_CLASS_CTL, false, true, true, 0),
            (
                vb::VB_OP_BYE,
                vb::VB_CLASS_CTL,
                true,
                true,
                true,
                vb::VB_OP_BYE_ACK,
            ),
            (vb::VB_OP_BYE_ACK, vb::VB_CLASS_CTL, false, true, true, 0),
            (vb::VB_OP_ERR, vb::VB_CLASS_CTL, false, true, true, 0),
            (
                vb::VB_OP_PING,
                vb::VB_CLASS_CTL,
                true,
                true,
                true,
                vb::VB_OP_PONG,
            ),
            (vb::VB_OP_PONG, vb::VB_CLASS_CTL, false, true, true, 0),
            (
                vb::VB_OP_FUNC_REQ,
                vb::VB_CLASS_FUNC,
                true,
                false,
                true,
                vb::VB_OP_FUNC_RESP,
            ),
            (
                vb::VB_OP_FUNC_RESP,
                vb::VB_CLASS_FUNC,
                false,
                true,
                false,
                0,
            ),
        ];
        for &(op, class, req, at_a, at_c, answer) in rows {
            assert_eq!(
                flow(class, op),
                Some(if req { Flow::Request } else { Flow::Response }),
                "flow({class},{op:#06x})"
            );
            assert_eq!(
                dir_legal(Role::Accepter, class, op),
                at_a,
                "dir@A op {op:#06x}"
            );
            assert_eq!(
                dir_legal(Role::Connector, class, op),
                at_c,
                "dir@C op {op:#06x}"
            );
            if req {
                assert_eq!(response_op(class, op), answer, "answered-by op {op:#06x}");
            }
        }
    }

    // ══ B. Session-state legality matrix (accepter) ═════════════════

    /// §3.4: only HELLO is legal before OPEN — request-class violations
    /// draw ERR+stay, response-class violations ERR+close (§6).
    #[test]
    fn pre_hello_nonhello_ops_are_bad_state() {
        for (class, op) in [
            (vb::VB_CLASS_CTL, vb::VB_OP_PING),
            (vb::VB_CLASS_CTL, vb::VB_OP_EXPORT),
            (vb::VB_CLASS_CTL, vb::VB_OP_BYE),
        ] {
            let mut s = Session::new(0);
            let p = [0u8; 8];
            let (rep, out) = feed(&mut s, &wframe(class, op, 7, &p));
            assert!(!rep.closed, "request-class violation survives");
            expect_err(&out, vb::VB_ERR_BAD_STATE, class, op, 7);
            assert_eq!(s.state(), AState::Hello);
        }
        // Response-class: BAD_STATE then the stream closes.
        let mut s = Session::new(0);
        let (rep, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_RESP, 7, &[0u8; 8]),
        );
        assert!(rep.closed);
        expect_err(
            &out,
            vb::VB_ERR_BAD_STATE,
            vb::VB_CLASS_FUNC,
            vb::VB_OP_FUNC_RESP,
            7,
        );
        assert_eq!(s.state(), AState::Closed);
        // Membership precedes state (§7 order): an unknown op pre-HELLO
        // is UNKNOWN_OP, not BAD_STATE.
        let mut s = Session::new(0);
        let (_r, out) = feed(&mut s, &wframe(vb::VB_CLASS_CTL, 0x00EE, 7, &[0; 4]));
        expect_err(&out, vb::VB_ERR_UNKNOWN_OP, vb::VB_CLASS_CTL, 0x00EE, 7);
        assert_eq!(s.state(), AState::Hello);
    }

    /// §3.4: a second HELLO inside OPEN is BAD_STATE, session survives.
    #[test]
    fn second_hello_is_bad_state() {
        let mut s = Session::new(0);
        open_session(&mut s);
        let hello = wframe(
            vb::VB_CLASS_CTL,
            vb::VB_OP_HELLO,
            2,
            &[1, 0, 1, 0, 0, 0, 0, 0],
        );
        let (rep, out) = feed(&mut s, &hello);
        assert!(!rep.closed);
        expect_err(
            &out,
            vb::VB_ERR_BAD_STATE,
            vb::VB_CLASS_CTL,
            vb::VB_OP_HELLO,
            2,
        );
        assert_eq!(s.state(), AState::Open);
    }

    /// §3.5: post-BYE ops draw BAD_STATE until the stream dies; a
    /// crossed BYE still earns BYE_ACK; BYE_ACK ends it.
    #[test]
    fn post_bye_ops_are_bad_state_then_close() {
        let mut s = Session::new(0);
        open_session(&mut s);
        s.send_bye(vb::VB_BYE_SHUTDOWN).unwrap();
        assert_eq!(s.state(), AState::Closing);
        // A PING after our BYE: post-BYE op → BAD_STATE, stays Closing.
        let (rep, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_PING, 9, &[0; 8]),
        );
        assert!(!rep.closed);
        expect_err(
            &out,
            vb::VB_ERR_BAD_STATE,
            vb::VB_CLASS_CTL,
            vb::VB_OP_PING,
            9,
        );
        assert_eq!(s.state(), AState::Closing);
        // A crossed BYE (peer also tearing down): BYE_ACK then close —
        // §3.5's teardown composes.
        let (rep, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_BYE, 8, &[1, 0, 0, 0]),
        );
        assert!(rep.closed);
        let fr = parse_all(&out);
        assert_eq!(fr[0].0.op, vb::VB_OP_BYE_ACK);
        assert_eq!(fr[0].0.tag, 8);
        assert_eq!(s.state(), AState::Closed);

        // The BYE_ACK path: Closing + matched BYE_ACK → closed.
        let mut s = Session::new(0);
        open_session(&mut s);
        let bye = s.send_bye(vb::VB_BYE_RESET).unwrap();
        let (rep, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_BYE_ACK, bye.tag, &[]),
        );
        assert!(rep.closed);
        assert!(out.is_empty(), "BYE_ACK answers, it is not answered");
        assert_eq!(s.state(), AState::Closed);
    }

    /// Direction violations → BAD_STATE; request-class survive,
    /// response-class close (§5 direction column + §6 rule).
    #[test]
    fn direction_violations_are_bad_state() {
        // Accepter inbound: A→C ops arriving at A. Response-class ops
        // close the stream — each needs a fresh open session.
        for (class, op, resp_class) in [
            (vb::VB_CLASS_CTL, vb::VB_OP_ATTACH, false),
            (vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ, false),
            (vb::VB_CLASS_CTL, vb::VB_OP_HELLO_ACK, true),
            (vb::VB_CLASS_CTL, vb::VB_OP_EXPORT_ACK, true),
        ] {
            let mut s = Session::new(0);
            open_session(&mut s);
            let min = vb::op_min_payload(class, op).unwrap() as usize;
            let (rep, out) = feed(&mut s, &wframe(class, op, 5, &vec![0u8; min]));
            expect_err(&out, vb::VB_ERR_BAD_STATE, class, op, 5);
            assert_eq!(rep.closed, resp_class, "op {op:#06x}");
        }
        // Connector inbound: C→A ops arriving at C — same shape.
        for (class, op, resp_class) in [
            (vb::VB_CLASS_CTL, vb::VB_OP_HELLO, false),
            (vb::VB_CLASS_CTL, vb::VB_OP_EXPORT, false),
            (vb::VB_CLASS_CTL, vb::VB_OP_ATTACH_ACK, true),
            (vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_RESP, true),
        ] {
            let mut c = Connector::new();
            let hello = c.connect(1, 1, 0).unwrap();
            let ack = wframe(
                vb::VB_CLASS_CTL,
                vb::VB_OP_HELLO_ACK,
                hello.tag,
                &[1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0],
            );
            let (_r, _o) = feedc(&mut c, &ack);
            assert_eq!(c.state(), CState::Open);
            let min = vb::op_min_payload(class, op).unwrap() as usize;
            let (rep, out) = feedc(&mut c, &wframe(class, op, 5, &vec![0u8; min]));
            expect_err(&out, vb::VB_ERR_BAD_STATE, class, op, 5);
            assert_eq!(rep.closed, resp_class, "op {op:#06x}");
        }
    }

    /// §3.2: no common version → ERR(UNSUPPORTED_VERSION) + close;
    /// an overlapping window negotiates the greatest common version and
    /// masks features to `VB_FEATURES_V1`.
    #[test]
    fn hello_version_negotiation_is_typed() {
        let mut s = Session::new(0);
        let bad = wframe(
            vb::VB_CLASS_CTL,
            vb::VB_OP_HELLO,
            3,
            &[2, 0, 9, 0, 0, 0, 0, 0],
        );
        let (rep, out) = feed(&mut s, &bad);
        assert!(rep.closed, "version refusal closes the stream");
        expect_err(
            &out,
            vb::VB_ERR_UNSUPPORTED_VERSION,
            vb::VB_CLASS_CTL,
            vb::VB_OP_HELLO,
            3,
        );
        assert_eq!(s.state(), AState::Closed);

        let mut s = Session::new(0);
        let ok = wframe(
            vb::VB_CLASS_CTL,
            vb::VB_OP_HELLO,
            3,
            &[0, 0, 7, 0, 0xFF, 0xFF, 0xFF, 0xFF],
        );
        let (_r, out) = feed(&mut s, &ok);
        let fr = parse_all(&out);
        let (_h, p) = &fr[0];
        assert_eq!(
            u16::from_le_bytes(p[0..2].try_into().unwrap()),
            1,
            "negotiate → 1"
        );
        assert_eq!(
            u32::from_le_bytes(p[4..8].try_into().unwrap()),
            0,
            "features = request ∩ VB_FEATURES_V1 — masked, never granted"
        );
        assert_eq!(s.state(), AState::Open);
    }

    /// Framing-level failures get one ERR then close — bad magic and
    /// oversize both (§2/§6), emitted unattributably (VB_TAG_NONE).
    #[test]
    fn framing_failures_err_then_close() {
        let mut s = Session::new(0);
        open_session(&mut s);
        let mut bad = wframe(vb::VB_CLASS_CTL, vb::VB_OP_PING, 1, &[0; 8]);
        bad[0] = b'X';
        let (rep, out) = feed(&mut s, &bad);
        assert!(rep.closed);
        expect_err(&out, vb::VB_ERR_MALFORMED, 0, 0, vb::VB_TAG_NONE);

        let mut s = Session::new(0);
        open_session(&mut s);
        let over = vb::encode_header(&vb::VbHeader {
            len: vb::VB_MAX_PAYLOAD + 1,
            class: vb::VB_CLASS_CTL,
            op: vb::VB_OP_PING,
            tag: 1,
        });
        let (rep, out) = feed(&mut s, &over);
        assert!(rep.closed);
        expect_err(&out, vb::VB_ERR_OVERSIZE, 0, 0, vb::VB_TAG_NONE);
    }

    // ══ C. Tag rules (§5.2) ═════════════════════════════════════════

    /// A request carrying tag 0 is MALFORMED — request ops never carry
    /// VB_TAG_NONE.
    #[test]
    fn tag_zero_on_request_is_malformed() {
        let mut s = Session::new(0);
        open_session(&mut s);
        let (rep, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_PING, 0, &[0; 8]),
        );
        assert!(!rep.closed);
        expect_err(
            &out,
            vb::VB_ERR_MALFORMED,
            vb::VB_CLASS_CTL,
            vb::VB_OP_PING,
            vb::VB_TAG_NONE,
        );
    }

    /// A response whose tag matches nothing in flight is REQ_UNKNOWN —
    /// a response-class violation, so the stream closes after the ERR.
    /// An inbound ERR is never answered (§6); an ERR with VB_TAG_NONE
    /// is unattributable-by-design and stays up.
    #[test]
    fn unmatched_response_tag_is_req_unknown_then_close() {
        let mut s = Session::new(0);
        open_session(&mut s);
        let (rep, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_PONG, 99, &[0; 8]),
        );
        assert!(rep.closed);
        expect_err(
            &out,
            vb::VB_ERR_REQ_UNKNOWN,
            vb::VB_CLASS_CTL,
            vb::VB_OP_PONG,
            99,
        );

        // An ERR with an unmatched nonzero tag: violation, but ERRs
        // never answer ERRs — close with no emit.
        let mut s = Session::new(0);
        open_session(&mut s);
        let errf = wframe(
            vb::VB_CLASS_CTL,
            vb::VB_OP_ERR,
            99,
            &[5, 0, 0, 0, 0, 0, 0x0C, 0x00],
        );
        let (rep, out) = feed(&mut s, &errf);
        assert!(rep.closed);
        assert!(out.is_empty(), "ERRs never answer ERRs");

        // An ERR with VB_TAG_NONE is legal-by-design: delivered to the
        // local consumer, session stays up.
        let mut s = Session::new(0);
        open_session(&mut s);
        let (rep, out) = feed(
            &mut s,
            &wframe(
                vb::VB_CLASS_CTL,
                vb::VB_OP_ERR,
                0,
                &[4, 0, 0, 0, 0, 0, 3, 0],
            ),
        );
        assert!(!rep.closed);
        assert!(out.is_empty());
        let evs = drain(&mut s);
        assert!(evs.iter().any(|e| matches!(
            e,
            Event::Err {
                code: 4,
                tag: vb::VB_TAG_NONE,
                ..
            }
        )));
    }

    /// A response that matches an in-flight tag but is the wrong kind
    /// for the request (PONG answering an ATTACH) is BAD_STATE+close.
    #[test]
    fn wrong_response_kind_is_bad_state() {
        let mut s = Session::new(0);
        open_session(&mut s);
        let ex = wframe(
            vb::VB_CLASS_CTL,
            vb::VB_OP_EXPORT,
            1,
            &[1, 0, 3, 0, b'b', b'l', b'k'],
        );
        let (_r, out) = feed(&mut s, &ex);
        let fr = parse_all(&out);
        let export_id = u32::from_le_bytes(fr[0].1[0..4].try_into().unwrap());
        let e = s.send_attach(export_id).unwrap();
        let (rep, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_PONG, e.tag, &[0; 8]),
        );
        assert!(rep.closed);
        expect_err(
            &out,
            vb::VB_ERR_BAD_STATE,
            vb::VB_CLASS_CTL,
            vb::VB_OP_PONG,
            e.tag,
        );
    }

    /// The in-flight window bounds inbound requests: the connector's
    /// deferred FUNC_REQ mode parks them; the 65th draws
    /// VB_ERR_INFLIGHT_FULL — never a dropped frame; reusing a parked
    /// tag is BAD_STATE.
    #[test]
    fn inflight_window_full_is_typed() {
        let a = Accepter::new();
        let mut s = a.accept();
        let mut c = Connector::new();
        let mut w: Wire<WIRE> = Wire::new();
        open_wire(&mut s, &mut c, &mut w);
        let (_eid, fh) = attach_live(&mut s, &mut c, &mut w, b"blk");
        c.set_defer_func(true);
        for i in 0..64u32 {
            let t = 1000 + i;
            let mut pay = [0u8; 8];
            pay[..4].copy_from_slice(&fh.to_le_bytes());
            let (rep, out) = feedc(
                &mut c,
                &wframe(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ, t, &pay),
            );
            assert!(!rep.closed);
            assert!(out.is_empty(), "deferred: no RESP yet");
        }
        assert_eq!(c.peer_inflight(), vb::VB_MAX_INFLIGHT as usize);
        // The 65th request past the window.
        let mut pay = [0u8; 8];
        pay[..4].copy_from_slice(&fh.to_le_bytes());
        let (_rep, out) = feedc(
            &mut c,
            &wframe(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ, 2000, &pay),
        );
        expect_err(
            &out,
            vb::VB_ERR_INFLIGHT_FULL,
            vb::VB_CLASS_FUNC,
            vb::VB_OP_FUNC_REQ,
            2000,
        );
        assert_eq!(c.peer_inflight(), vb::VB_MAX_INFLIGHT as usize);
        // Reuse of a parked tag is BAD_STATE.
        let (_rep, out) = feedc(
            &mut c,
            &wframe(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ, 1000, &pay),
        );
        expect_err(
            &out,
            vb::VB_ERR_BAD_STATE,
            vb::VB_CLASS_FUNC,
            vb::VB_OP_FUNC_REQ,
            1000,
        );
    }

    /// The accepter's own outbound window is equally bounded: 64
    /// requests in flight → the 65th send is a typed local refusal.
    #[test]
    fn outbound_window_is_bounded() {
        let a = Accepter::new();
        let mut s = a.accept();
        let mut c = Connector::new();
        let mut w: Wire<WIRE> = Wire::new();
        open_wire(&mut s, &mut c, &mut w);
        let (_eid, fh) = attach_live(&mut s, &mut c, &mut w, b"blk");
        c.set_defer_func(true);
        for i in 0..64u32 {
            s.send_func_req(fh, i, &[]).unwrap().write_to(&mut w.a_out);
            w.pump(&mut s, &mut c);
        }
        assert_eq!(s.inflight(), vb::VB_MAX_INFLIGHT as usize);
        assert_eq!(
            s.send_func_req(fh, 65, &[]).map(|_| ()),
            Err(vb::VB_ERR_INFLIGHT_FULL),
            "the 65th outbound request is a typed refusal, not a drop"
        );
    }

    /// PONG must echo the PING's nonce verbatim — a mismatched echo is
    /// VB_ERR_MALFORMED at the requester (§5.1).
    #[test]
    fn pong_nonce_mismatch_is_malformed() {
        let mut s = Session::new(0);
        open_session(&mut s);
        let ping = s.send_ping(0xDEAD_BEEF_CAFE).unwrap();
        let (rep, out) = feed(
            &mut s,
            &wframe(
                vb::VB_CLASS_CTL,
                vb::VB_OP_PONG,
                ping.tag,
                &9u64.to_le_bytes(),
            ),
        );
        assert!(rep.closed);
        expect_err(
            &out,
            vb::VB_ERR_MALFORMED,
            vb::VB_CLASS_CTL,
            vb::VB_OP_PONG,
            ping.tag,
        );

        let mut s = Session::new(0);
        open_session(&mut s);
        let ping = s.send_ping(0xDEAD_BEEF_CAFE).unwrap();
        let (rep, _out) = feed(
            &mut s,
            &wframe(
                vb::VB_CLASS_CTL,
                vb::VB_OP_PONG,
                ping.tag,
                &0xDEAD_BEEF_CAFEu64.to_le_bytes(),
            ),
        );
        assert!(!rep.closed);
        let evs = drain(&mut s);
        assert!(evs
            .iter()
            .any(|e| matches!(e, Event::Pong { nonce } if *nonce == 0xDEAD_BEEF_CAFE)));
        assert_eq!(s.inflight(), 0, "the PING's tag is resolved");
    }

    // ══ D. Round-trip over the byte pipe ═════════════════════════════

    /// The full happy-path conversation, frame by frame: HELLO →
    /// EXPORT → ATTACH → FUNC_REQ → FUNC_RESP (echo) → PING → PONG →
    /// DETACH → BYE — every emitted frame decoded and field-checked.
    #[test]
    fn full_session_round_trip() {
        let mut acc = Accepter::new();
        let mut s = acc.accept();
        let mut c = Connector::new();
        let mut w: Wire<WIRE> = Wire::new();

        // HELLO → HELLO_ACK {v1, reserved 0, features 0, epoch 1}.
        let epoch = open_wire(&mut s, &mut c, &mut w);
        assert_eq!(epoch, 1);
        acc.absorb(&s);
        assert_eq!(acc.epoch(), 1);
        assert_eq!(s.negotiated_version(), vb::VB_VERSION);
        let cev = drainc(&mut c);
        assert!(cev.iter().any(|e| matches!(
            e,
            Event::SessionOpen {
                epoch: 1,
                features: 0
            }
        )));
        drain(&mut s);

        // EXPORT → EXPORT_ACK {export_id≠0}.
        c.send_export(vb::VB_FUNC_CLASS_BLK, b"blk0")
            .unwrap()
            .write_to(&mut w.c_out);
        w.pump(&mut s, &mut c);
        let export_id = c.export_acked(b"blk0").unwrap();
        assert_ne!(export_id, 0, "export-id 0 is never allocated");
        assert!(s.export_live(export_id));

        // ATTACH → ATTACH_ACK {fh≠0}; the fh is live at both ends.
        s.send_attach(export_id).unwrap().write_to(&mut w.a_out);
        w.pump(&mut s, &mut c);
        let aev = drain(&mut s);
        let fh = aev
            .iter()
            .find_map(|e| match e {
                Event::Attached { fh, export_id: e } if *e == export_id => Some(*fh),
                _ => None,
            })
            .expect("Attached event");
        assert!(s.fh_live(fh));
        assert!(c.fh_live(fh));

        // FUNC_REQ → FUNC_RESP (the double echoes args, status 0).
        s.send_func_req(fh, 7, &[0xA5; 16])
            .unwrap()
            .write_to(&mut w.a_out);
        w.pump(&mut s, &mut c);
        let aev = drain(&mut s);
        assert!(aev.iter().any(|e| matches!(
            e,
            Event::FuncResp {
                fh: got,
                status: 0,
                body_len: 16,
            } if *got == fh
        )));

        // PING → PONG, nonce + tag echoed.
        s.send_ping(0x1111_2222_3333_4444)
            .unwrap()
            .write_to(&mut w.a_out);
        w.pump(&mut s, &mut c);
        let aev = drain(&mut s);
        assert!(aev
            .iter()
            .any(|e| matches!(e, Event::Pong { nonce } if *nonce == 0x1111_2222_3333_4444)));

        // DETACH → DETACH_ACK; the fh dies at both ends.
        s.send_detach(fh).unwrap().write_to(&mut w.a_out);
        w.pump(&mut s, &mut c);
        let aev = drain(&mut s);
        assert!(aev
            .iter()
            .any(|e| matches!(e, Event::Detached { fh: got } if *got == fh)));
        assert!(!s.fh_live(fh) && !c.fh_live(fh));

        // BYE → BYE_ACK; both ends closed, the wire dies.
        s.send_bye(vb::VB_BYE_SHUTDOWN)
            .unwrap()
            .write_to(&mut w.a_out);
        let rep = w.pump(&mut s, &mut c);
        assert!(rep.closed);
        assert_eq!(s.state(), AState::Closed);
        assert_eq!(c.state(), CState::Closed);
    }

    /// §4/§6 FUNCTION_UNKNOWN: unknown export-id on ATTACH, dead fh on
    /// FUNC_REQ/DETACH — at both the local API surface and on the wire.
    #[test]
    fn function_unknown_matrix() {
        let mut acc = Accepter::new();
        let mut s = acc.accept();
        let mut c = Connector::new();
        let mut w: Wire<WIRE> = Wire::new();
        open_wire(&mut s, &mut c, &mut w);
        acc.absorb(&s);
        drain(&mut s);
        drainc(&mut c);

        // Local surface: attach/detach/func_req naming unknown ids are
        // typed local refusals, never emitted.
        assert_eq!(
            s.send_attach(42).map(|_| ()),
            Err(vb::VB_ERR_FUNCTION_UNKNOWN)
        );
        assert_eq!(
            s.send_detach(42).map(|_| ()),
            Err(vb::VB_ERR_FUNCTION_UNKNOWN)
        );
        assert_eq!(
            s.send_func_req(42, 0, &[]).map(|_| ()),
            Err(vb::VB_ERR_FUNCTION_UNKNOWN)
        );

        // Wire surface at the connector: ATTACH on a never-exported id.
        let (rep, out) = feedc(
            &mut c,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_ATTACH, 5, &[9, 0, 0, 0]),
        );
        assert!(!rep.closed);
        expect_err(
            &out,
            vb::VB_ERR_FUNCTION_UNKNOWN,
            vb::VB_CLASS_CTL,
            vb::VB_OP_ATTACH,
            5,
        );

        // Attach a real export, detach it peer-side, probe the dead fh.
        let (_eid, fh) = attach_live(&mut s, &mut c, &mut w, b"blk");
        c.send_detach(fh).unwrap().write_to(&mut w.c_out);
        w.pump(&mut s, &mut c);
        assert!(!s.fh_live(fh) && !c.fh_live(fh));
        let mut pay = [0u8; 8];
        pay[..4].copy_from_slice(&fh.to_le_bytes());
        let (_r, out) = feedc(
            &mut c,
            &wframe(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ, 7, &pay),
        );
        expect_err(
            &out,
            vb::VB_ERR_FUNCTION_UNKNOWN,
            vb::VB_CLASS_FUNC,
            vb::VB_OP_FUNC_REQ,
            7,
        );
        let (_r, out) = feedc(
            &mut c,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_DETACH, 8, &fh.to_le_bytes()),
        );
        expect_err(
            &out,
            vb::VB_ERR_FUNCTION_UNKNOWN,
            vb::VB_CLASS_CTL,
            vb::VB_OP_DETACH,
            8,
        );
    }

    /// DQ-VB-2: a busy function declines attachment → FUNCTION_BUSY;
    /// the refused ATTACH's tag resolves (the request terminated).
    #[test]
    fn function_busy_when_declined() {
        let mut acc = Accepter::new();
        let mut s = acc.accept();
        let mut c = Connector::new();
        let mut w: Wire<WIRE> = Wire::new();
        open_wire(&mut s, &mut c, &mut w);
        drain(&mut s);
        drainc(&mut c);
        c.send_export(vb::VB_FUNC_CLASS_BLK, b"blk")
            .unwrap()
            .write_to(&mut w.c_out);
        w.pump(&mut s, &mut c);
        let eid = c.export_acked(b"blk").unwrap();
        c.set_export_busy(eid, true);
        s.send_attach(eid).unwrap().write_to(&mut w.a_out);
        w.pump(&mut s, &mut c);
        let aev = drain(&mut s);
        assert!(aev.iter().any(|e| matches!(
            e,
            Event::Err {
                code: vb::VB_ERR_FUNCTION_BUSY,
                orig_op: vb::VB_OP_ATTACH,
                ..
            }
        )));
        assert_eq!(s.inflight(), 0, "the refused ATTACH's tag resolved");
    }

    /// EXPORT payload rules: reserved func_class → UNKNOWN_OP, name_len
    /// that fails exact-consume or the bound → MALFORMED, duplicate
    /// live name → BAD_STATE.
    #[test]
    fn export_field_rules() {
        let mut s = Session::new(0);
        open_session(&mut s);
        for class_f in [0u16, 3, 0xFFFF] {
            let mut p = class_f.to_le_bytes().to_vec();
            p.extend_from_slice(&1u16.to_le_bytes());
            p.push(b'x');
            let (_r, out) = feed(&mut s, &wframe(vb::VB_CLASS_CTL, vb::VB_OP_EXPORT, 1, &p));
            expect_err(
                &out,
                vb::VB_ERR_UNKNOWN_OP,
                vb::VB_CLASS_CTL,
                vb::VB_OP_EXPORT,
                1,
            );
        }
        // name_len ≠ payload tail → MALFORMED.
        let (_r, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_EXPORT, 1, &[1, 0, 9, 0, b'x']),
        );
        expect_err(
            &out,
            vb::VB_ERR_MALFORMED,
            vb::VB_CLASS_CTL,
            vb::VB_OP_EXPORT,
            1,
        );
        // name_len past VB_NAME_MAX → MALFORMED.
        let mut p = vec![1u8, 0, 33, 0];
        p.extend(std::iter::repeat_n(b'x', 33));
        let (_r, out) = feed(&mut s, &wframe(vb::VB_CLASS_CTL, vb::VB_OP_EXPORT, 1, &p));
        expect_err(
            &out,
            vb::VB_ERR_MALFORMED,
            vb::VB_CLASS_CTL,
            vb::VB_OP_EXPORT,
            1,
        );
        // Legal export, then the same live name again → BAD_STATE.
        let (_r, _o) = feed(
            &mut s,
            &wframe(
                vb::VB_CLASS_CTL,
                vb::VB_OP_EXPORT,
                1,
                &[1, 0, 3, 0, b'b', b'l', b'k'],
            ),
        );
        let (_r, out) = feed(
            &mut s,
            &wframe(
                vb::VB_CLASS_CTL,
                vb::VB_OP_EXPORT,
                2,
                &[1, 0, 3, 0, b'b', b'l', b'k'],
            ),
        );
        expect_err(
            &out,
            vb::VB_ERR_BAD_STATE,
            vb::VB_CLASS_CTL,
            vb::VB_OP_EXPORT,
            2,
        );
    }

    /// §3.3/§3.6 epoch semantics: HELLO_ACK carries the bumped counter;
    /// a reconnect mints a fresh one; ids minted under a dead epoch are
    /// dead (stale-epoch references → typed ERRs); a HELLO_ACK whose
    /// epoch does not advance is itself a violation.
    #[test]
    fn epoch_bumps_and_dead_epoch_ids_die() {
        let mut acc = Accepter::new();
        let mut s = acc.accept();
        let (v1, e1) = open_session(&mut s);
        assert_eq!(v1, 1);
        assert_eq!(e1, 1, "first accepted HELLO bumps epoch to 1");
        acc.absorb(&s);
        assert_eq!(acc.epoch(), 1);
        // Live objects under epoch 1.
        let (_r, out) = feed(
            &mut s,
            &wframe(
                vb::VB_CLASS_CTL,
                vb::VB_OP_EXPORT,
                1,
                &[1, 0, 3, 0, b'b', b'l', b'k'],
            ),
        );
        let eid = u32::from_le_bytes(parse_all(&out)[0].1[0..4].try_into().unwrap());
        s.close();
        acc.absorb(&s);
        // Reconnect: a fresh session, epoch bumps again, old ids dead.
        let mut s2 = acc.accept();
        let (_v, e2) = open_session(&mut s2);
        assert_eq!(e2, 2, "per-session bump is monotonic");
        assert_eq!(
            s2.send_attach(eid).map(|_| ()),
            Err(vb::VB_ERR_FUNCTION_UNKNOWN),
            "a dead-epoch export id is unknown"
        );
        acc.absorb(&s2);

        // Connector side: the daemon re-dials off Closed; a HELLO_ACK
        // whose epoch does not advance past the last one seen is the
        // stale-epoch artifact on the wire → BAD_STATE + close.
        let mut c = Connector::new();
        let hello = c.connect(1, 1, 0).unwrap();
        let ack_old = wframe(
            vb::VB_CLASS_CTL,
            vb::VB_OP_HELLO_ACK,
            hello.tag,
            &[1, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0],
        );
        let (_r, _o) = feedc(&mut c, &ack_old);
        assert_eq!(c.epoch(), 5);
        c.close();
        let hello2 = c.connect(1, 1, 0).unwrap();
        let ack_stale = wframe(
            vb::VB_CLASS_CTL,
            vb::VB_OP_HELLO_ACK,
            hello2.tag,
            &[1, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0],
        );
        let (rep, out) = feedc(&mut c, &ack_stale);
        assert!(rep.closed);
        expect_err(
            &out,
            vb::VB_ERR_BAD_STATE,
            vb::VB_CLASS_CTL,
            vb::VB_OP_HELLO_ACK,
            hello2.tag,
        );
    }

    /// §3.6's local surface: an in-flight request abandoned by epoch
    /// death is surfaced to the local consumer as VB_ERR_FAULT — never
    /// silently.
    #[test]
    fn abandoned_inflight_requests_surface_fault() {
        let mut s = Session::new(0);
        open_session(&mut s);
        drain(&mut s);
        let _p = s.send_ping(7).unwrap();
        s.close();
        let evs = drain(&mut s);
        let faults = evs
            .iter()
            .filter(|e| matches!(e, Event::Err { code, .. } if *code == vb::VB_ERR_FAULT))
            .count();
        assert_eq!(faults, 1, "the abandoned PING surfaces one FAULT");
        assert!(evs.iter().any(|e| matches!(e, Event::Closed)));
    }

    /// §6's closed space is still total — every code is reachable in
    /// the machine, not just declared: one scenario per code, the
    /// emitted/surfaced ERR asserted.
    #[test]
    fn all_err_codes_reachable() {
        let mut seen: BTreeMap<u32, &'static str> = BTreeMap::new();
        // 1 MALFORMED — short payload.
        let mut s = Session::new(0);
        let (_r, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_PING, 1, &[0; 3]),
        );
        let fr = parse_all(&out);
        seen.insert(
            u32::from_le_bytes(fr[0].1[0..4].try_into().unwrap()),
            "MALFORMED",
        );
        // 2 UNSUPPORTED_VERSION.
        let mut s = Session::new(0);
        let (_r, out) = feed(
            &mut s,
            &wframe(
                vb::VB_CLASS_CTL,
                vb::VB_OP_HELLO,
                1,
                &[5, 0, 9, 0, 0, 0, 0, 0],
            ),
        );
        seen.insert(
            u32::from_le_bytes(parse_all(&out)[0].1[0..4].try_into().unwrap()),
            "UNSUPPORTED_VERSION",
        );
        // 3 UNKNOWN_CLASS.
        let mut s = Session::new(0);
        let (_r, out) = feed(&mut s, &wframe(9, 1, 1, &[]));
        seen.insert(
            u32::from_le_bytes(parse_all(&out)[0].1[0..4].try_into().unwrap()),
            "UNKNOWN_CLASS",
        );
        // 4 UNKNOWN_OP.
        let mut s = Session::new(0);
        let (_r, out) = feed(&mut s, &wframe(vb::VB_CLASS_CTL, 0x77, 1, &[]));
        seen.insert(
            u32::from_le_bytes(parse_all(&out)[0].1[0..4].try_into().unwrap()),
            "UNKNOWN_OP",
        );
        // 5 BAD_STATE — second HELLO.
        let mut s = Session::new(0);
        open_session(&mut s);
        let (_r, out) = feed(
            &mut s,
            &wframe(
                vb::VB_CLASS_CTL,
                vb::VB_OP_HELLO,
                9,
                &[1, 0, 1, 0, 0, 0, 0, 0],
            ),
        );
        seen.insert(
            u32::from_le_bytes(parse_all(&out)[0].1[0..4].try_into().unwrap()),
            "BAD_STATE",
        );
        // 6 OVERSIZE.
        let mut s = Session::new(0);
        let over = vb::encode_header(&vb::VbHeader {
            len: vb::VB_MAX_PAYLOAD + 1,
            class: 0,
            op: 1,
            tag: 1,
        });
        let (_r, out) = feed(&mut s, &over);
        seen.insert(
            u32::from_le_bytes(parse_all(&out)[0].1[0..4].try_into().unwrap()),
            "OVERSIZE",
        );
        // 7 FUNCTION_UNKNOWN — dead fh on DETACH.
        let mut s = Session::new(0);
        open_session(&mut s);
        let (_r, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_DETACH, 1, &77u32.to_le_bytes()),
        );
        seen.insert(
            u32::from_le_bytes(parse_all(&out)[0].1[0..4].try_into().unwrap()),
            "FUNCTION_UNKNOWN",
        );
        // 8 FUNCTION_BUSY — the connector's decline.
        let mut acc = Accepter::new();
        let mut s = acc.accept();
        let mut c = Connector::new();
        let mut w: Wire<WIRE> = Wire::new();
        open_wire(&mut s, &mut c, &mut w);
        c.send_export(vb::VB_FUNC_CLASS_BLK, b"b")
            .unwrap()
            .write_to(&mut w.c_out);
        w.pump(&mut s, &mut c);
        c.set_export_busy(c.export_acked(b"b").unwrap(), true);
        s.send_attach(c.export_acked(b"b").unwrap())
            .unwrap()
            .write_to(&mut w.a_out);
        w.pump(&mut s, &mut c);
        for e in drain(&mut s) {
            if let Event::Err { code, .. } = e {
                seen.insert(code, "FUNCTION_BUSY");
            }
        }
        // 9 REQ_UNKNOWN — unmatched PONG.
        let mut s = Session::new(0);
        open_session(&mut s);
        let (_r, out) = feed(
            &mut s,
            &wframe(vb::VB_CLASS_CTL, vb::VB_OP_PONG, 64, &[0; 8]),
        );
        seen.insert(
            u32::from_le_bytes(parse_all(&out)[0].1[0..4].try_into().unwrap()),
            "REQ_UNKNOWN",
        );
        // 10 INFLIGHT_FULL — the table's bound, typed.
        let mut t = TagTable::new();
        for i in 0..vb::VB_MAX_INFLIGHT {
            t.add(i + 1, vb::VB_OP_PING, 0).unwrap();
        }
        assert_eq!(t.add(999, vb::VB_OP_PING, 0), Err(vb::VB_ERR_INFLIGHT_FULL));
        seen.insert(vb::VB_ERR_INFLIGHT_FULL, "INFLIGHT_FULL");
        // 11 FAULT — the abandoned-request surface.
        let mut s = Session::new(0);
        open_session(&mut s);
        let _ = s.send_ping(1).unwrap();
        s.close();
        for e in drain(&mut s) {
            if let Event::Err { code, .. } = e {
                seen.insert(code, "FAULT");
            }
        }
        for code in 1..=vb::VB_ERR_COUNT {
            assert!(seen.contains_key(&code), "ERR code {code} unreachable");
        }
        assert_eq!(
            seen.len() as u32,
            vb::VB_ERR_COUNT,
            "bijection: no stray codes"
        );
    }

    // ══ E. Deterministic fuzz — seeded PRNG streams ═════════════════

    /// splitmix64 — the seeded PRNG the fuzz legs ride (deterministic;
    /// seeds reported in the ledger).
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
        fn byte(&mut self) -> u8 {
            self.next() as u8
        }
    }

    /// Decode is total: 10⁶ seeded byte strings — every head decodes to
    /// Need/Frame/Fatal, and every Frame is internally consistent
    /// (consumed == 16 + len, len ≤ VB_MAX_PAYLOAD).
    #[test]
    fn fuzz_decode_totality() {
        const ITERS: usize = 1_000_000;
        const SEED: u64 = 0x1357_9BDF_2468_ACE0;
        let mut rng = Rng(SEED);
        let (mut need, mut frame, mut fatal) = (0usize, 0usize, 0usize);
        let mut buf = vec![0u8; 160];
        for _ in 0..ITERS {
            let n = 1 + rng.below(160) as usize;
            for b in buf[..n].iter_mut() {
                *b = rng.byte();
            }
            // Three strata: ~⅓ keep a plausible header (correct magic,
            // bounded len → Frame or Need), ~⅓ oversize len → Fatal,
            // ~⅓ raw noise → Fatal. All three outcomes get exercised.
            match rng.below(3) {
                0 if n >= vb::VB_HDR_LEN as usize => {
                    buf[..4].copy_from_slice(&vb::VB_MAGIC.to_le_bytes());
                    buf[4..8].copy_from_slice(&(rng.below(200) as u32).to_le_bytes());
                }
                1 if n >= vb::VB_HDR_LEN as usize => {
                    buf[..4].copy_from_slice(&vb::VB_MAGIC.to_le_bytes());
                    buf[4..8].copy_from_slice(
                        &(vb::VB_MAX_PAYLOAD + 1 + rng.below(1000) as u32).to_le_bytes(),
                    );
                }
                _ => {}
            }
            match try_decode(&buf[..n]) {
                Decode::Need(m) => {
                    need += 1;
                    assert!(m >= 1 && m <= vb::VB_MAX_FRAME as usize);
                }
                Decode::Fatal(code) => {
                    fatal += 1;
                    assert!(code == vb::VB_ERR_MALFORMED || code == vb::VB_ERR_OVERSIZE);
                }
                Decode::Frame { consumed, hdr } => {
                    frame += 1;
                    assert_eq!(consumed, vb::VB_HDR_LEN + hdr.len as usize);
                    assert!(hdr.len <= vb::VB_MAX_PAYLOAD);
                    assert!(consumed <= n);
                }
            }
        }
        assert_eq!(need + frame + fatal, ITERS);
        assert!(
            frame > 0 && fatal > 0,
            "seed {SEED:#x}: need={need} frame={frame} fatal={fatal}"
        );
    }

    /// Session-machine totality: 10⁶ seeded frames + byte noise through
    /// the accepter and the double — no panic, every outcome a typed
    /// result, every emitted byte re-decodes to well-formed frames,
    /// and the machines' state enums stay inside their closed sets.
    /// A closed endpoint is reconnected/re-dialed and run continues.
    #[test]
    fn fuzz_session_totality() {
        const ITERS: usize = 1_000_000;
        const SEED: u64 = 0xF00D_CAFE_1234_5678;
        let mut rng = Rng(SEED);
        let mut acc = Accepter::new();
        let mut s = acc.accept();
        let mut c = Connector::new();
        c.connect(1, 1, 0).unwrap();
        let mut rx: Q<WIRE> = Q::new();
        let mut tx: Q<WIRE> = Q::new();
        let mut frames = 0u64;
        let mut errs = 0u64;
        let mut closes = 0u64;
        let mut buf = vec![0u8; 200];
        for _ in 0..ITERS {
            // Mix: ~half structured frames, half raw noise.
            let n = if rng.below(2) == 0 {
                let class = rng.below(4) as u16;
                let op = rng.below(0x12) as u16;
                let tag = [0u32, 1, 2, rng.below(70) as u32][rng.below(4) as usize];
                let plen = rng.below(24) as usize;
                for b in buf[..plen].iter_mut() {
                    *b = rng.byte();
                }
                let f = wframe(class, op, tag, &buf[..plen]);
                let m = f.len().min(200);
                buf[..m].copy_from_slice(&f[..m]);
                m
            } else {
                let n = 1 + rng.below(180) as usize;
                for b in buf[..n].iter_mut() {
                    *b = rng.byte();
                }
                n
            };
            // An undrainable residue (a declared len that never
            // completes) can fill the queue — a desync is itself a
            // fuzz event; drop the residue and keep going.
            if rx.push(&buf[..n]).is_err() {
                rx.clear();
            }
            let rep = if rng.below(2) == 0 {
                s.feed_wire(&mut rx, &mut tx)
            } else {
                c.feed_wire(&mut rx, &mut tx)
            };
            frames += rep.frames as u64;
            closes += rep.closed as u64;
            // Every emitted byte must re-decode to well-formed frames —
            // the machines never put garbage on the wire.
            let out = tx.as_slice().to_vec();
            for (h, _p) in parse_all(&out) {
                if h.op == vb::VB_OP_ERR && h.class == vb::VB_CLASS_CTL {
                    errs += 1;
                }
            }
            tx.clear();
            if rep.closed {
                if s.state() == AState::Closed {
                    acc.absorb(&s);
                    s = acc.accept();
                }
                if c.state() == CState::Closed {
                    c.close();
                    let _ = c.connect(1, 1, 0);
                }
                rx.clear();
            }
            // The state enums are closed sets — the machines always sit
            // in one of their variants.
            assert!(matches!(
                s.state(),
                AState::Closed | AState::Hello | AState::Open | AState::Closing
            ));
            assert!(matches!(
                c.state(),
                CState::Closed
                    | CState::Connecting
                    | CState::HelloSent
                    | CState::Open
                    | CState::Closing
            ));
        }
        assert!(
            frames > ITERS as u64 / 4,
            "fuzz must exercise the machines: {frames} frames"
        );
        assert!(errs > 0, "fuzz must produce typed ERRs: {errs}");
        let _ = closes;
    }
}
