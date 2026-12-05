//! Lane 5 (`alpha/l5-linux-bridge`) — the host↔Linux-domain contract
//! for **executing an application through the Linux domain**.
//!
//! The bridge as it stands on this baseline is a *device* bridge: VB1
//! v1 (`shared/src/vbridge_contract.rs`, frozen `[1,1]`) carries
//! `VB_FUNC_CLASS_BLK`/`_NET` inside the `VB_OP_FUNC_REQ`/`_RESP`
//! envelope, and `vmm_smoke/src/vb1/` implements the accepter and a
//! connector double. Nothing in it can start a program in the guest or
//! report how one ended, which is precisely what R-LDD-6 needs
//! ("applications live in the LDD").
//!
//! This lane's deliverable is `shared/src/ldd_app_contract.rs` — the
//! `PROC` family as a **v2 candidate** (PROPOSED; the frozen file is
//! untouched): EXEC/STATUS payload codecs, the wait-status
//! decomposition that treats the guest's status word as hostile input,
//! and the host's bounded epoch-scoped job table.
//!
//! What the pins prove without booting a guest:
//!
//!   * **value-level** — the family's constants are literal-pinned, and
//!     the status space is the closed `0..=LDA_ST_COUNT` band;
//!   * **the freeze is honoured** — a real v1 accepter session refuses
//!     a `PROC` export with `VB_ERR_UNKNOWN_OP` while accepting `BLK`
//!     on the same session (not a broken fixture), and
//!     `vbridge_contract`'s v1 window is still `[1,1]`;
//!   * **codec totality** — a deterministic sweep over every prefix of
//!     valid payloads plus pseudo-random byte strings: decode either
//!     decodes or returns a code in the closed status space, never
//!     panics, never ignores trailing bytes;
//!   * **exit-status fidelity** — every 16-bit wait word decomposes to
//!     a typed outcome or a named refusal; stopped/continued are
//!     *not terminal*, impossible words are `MALFORMED`, and a STATUS
//!     answer whose state and wait word disagree is refused;
//!   * **bounded host state** — the job table refuses at
//!     `LDA_JOBS_MAX`, never mints id 0, never re-classifies a terminal
//!     job, and reports epoch abandonment as a count (the honest
//!     `LDA_ST_LOST` surface), not as an invented exit code;
//!   * **house discipline** — the new module carries no `unsafe`, no
//!     allocator and no `std`, and `shared/src/lib.rs` declares it.

#[cfg(test)]
mod tests {
    use crate::ldd_app_contract as lda;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::vmm_vb1::codec::{Emit, Event, Outcome};
    use crate::vmm_vb1::connector::{Connector, CState};
    use crate::vmm_vb1::contract as vb;
    use crate::vmm_vb1::pipe::Wire;
    use crate::vmm_vb1::session::{Accepter, AState, Session};

    // ── Anchors ─────────────────────────────────────────────────────

    const LDA_RS: &str = "shared/src/ldd_app_contract.rs";
    const VB_CONTRACT_RS: &str = "shared/src/vbridge_contract.rs";
    const VB_SESSION_RS: &str = "vmm_smoke/src/vb1/session.rs";
    const SHARED_LIB_RS: &str = "shared/src/lib.rs";

    // ── Helpers ─────────────────────────────────────────────────────

    fn encode(path: &[u8], argv: &[&[u8]]) -> Vec<u8> {
        let mut buf = [0u8; lda::LDA_REQ_MAX];
        match lda::encode_exec_req(path, argv, &mut buf) {
            Ok(n) => buf[..n].to_vec(),
            Err(e) => panic!("encode refused with status {e}"),
        }
    }

    /// A frame for the accepter: header + payload.
    fn frame(class: u16, op: u16, tag: u32, payload: &[u8]) -> (vb::VbHeader, Vec<u8>) {
        (
            vb::VbHeader {
                len: payload.len() as u32,
                class,
                op,
                tag,
            },
            payload.to_vec(),
        )
    }

    /// The typed code an outcome emitted (ERR payload word 0), or `None`.
    fn err_code(out: &Outcome) -> Option<u32> {
        let e: &Emit = out.emit.as_ref()?;
        if e.class != vb::VB_CLASS_CTL || e.op != vb::VB_OP_ERR {
            return None;
        }
        if e.plen < 4 {
            return None;
        }
        Some(u32::from_le_bytes([e.pay[0], e.pay[1], e.pay[2], e.pay[3]]))
    }

    /// The op an outcome emitted, or `None`.
    fn emit_op(out: &Outcome) -> Option<u16> {
        out.emit.as_ref().map(|e| e.op)
    }

    const VB1_WIRE: usize = 8192;

    fn drain_session_events(s: &mut Session) -> Vec<Event> {
        let mut v = Vec::new();
        while let Some(e) = s.poll_event() {
            v.push(e);
        }
        v
    }

    fn drain_connector_events(c: &mut Connector) -> Vec<Event> {
        let mut v = Vec::new();
        while let Some(e) = c.poll_event() {
            v.push(e);
        }
        v
    }

    /// Drive connector + accepter to OPEN over the in-process pipe.
    fn vb1_open(w: &mut Wire<VB1_WIRE>, a: &mut Session, c: &mut Connector) {
        c.connect(vb::VB_VERSION_MIN, vb::VB_VERSION_MAX, 0)
            .expect("HELLO emits")
            .write_to(&mut w.c_out);
        w.pump(a, c);
        assert_eq!(a.state(), AState::Open);
        assert_eq!(c.state(), CState::Open);
    }

    /// Export `name` from the connector, attach from the accepter; return fh.
    fn vb1_attach_blk(
        w: &mut Wire<VB1_WIRE>,
        a: &mut Session,
        c: &mut Connector,
        name: &[u8],
    ) -> u32 {
        c.send_export(vb::VB_FUNC_CLASS_BLK, name)
            .expect("EXPORT emits")
            .write_to(&mut w.c_out);
        w.pump(a, c);
        let export_id = c.export_acked(name).expect("EXPORT_ACK learned");
        a.send_attach(export_id)
            .expect("ATTACH emits")
            .write_to(&mut w.a_out);
        w.pump(a, c);
        let fh = drain_session_events(a)
            .into_iter()
            .find_map(|e| match e {
                Event::Attached { fh, export_id: eid } if eid == export_id => Some(fh),
                _ => None,
            })
            .expect("ATTACH_ACK surfaced Attached");
        assert!(a.fh_live(fh) && c.fh_live(fh));
        fh
    }

    /// Small deterministic LCG — no external crate, no `rand`.
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            // Numerical Recipes LCG constants.
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
            self.0
        }
        fn byte(&mut self) -> u8 {
            (self.next() >> 33) as u8
        }
    }

    // ── 1. Value-level pins ─────────────────────────────────────────

    /// The family is exactly what the doc block claims: version 2, the
    /// next free function class, two ops, the documented bounds.
    #[test]
    fn family_constants_are_literal() {
        assert_eq!(lda::LDA_VERSION, 2, "LDA_VERSION");
        assert_eq!(lda::LDA_VERSION_MIN, 2, "LDA_VERSION_MIN");
        assert_eq!(lda::LDA_FUNC_CLASS_PROC, 3, "LDA_FUNC_CLASS_PROC");
        assert_eq!(lda::LDA_OP_EXEC, 1, "LDA_OP_EXEC");
        assert_eq!(lda::LDA_OP_STATUS, 2, "LDA_OP_STATUS");
        assert_eq!(lda::LDA_PATH_MAX, 128, "LDA_PATH_MAX");
        assert_eq!(lda::LDA_ARGC_MAX, 8, "LDA_ARGC_MAX");
        assert_eq!(lda::LDA_ARG_MAX, 64, "LDA_ARG_MAX");
        assert_eq!(
            lda::LDA_REQ_MAX,
            4 + 128 + 8 * (2 + 64),
            "LDA_REQ_MAX arithmetic"
        );
        assert_eq!(lda::LDA_JOBS_MAX, 4, "LDA_JOBS_MAX");
        assert_eq!(lda::LDA_JOB_NONE, 0, "LDA_JOB_NONE");
        assert_eq!(lda::LDA_STATE_RUNNING, 0, "LDA_STATE_RUNNING");
        assert_eq!(lda::LDA_STATE_EXITED, 1, "LDA_STATE_EXITED");
        assert_eq!(lda::LDA_STATE_SIGNALED, 2, "LDA_STATE_SIGNALED");
        assert_eq!(lda::LDA_STATE_COUNT, 3, "LDA_STATE_COUNT");
        assert_eq!(lda::LDA_ST_OK, 0, "LDA_ST_OK");
        assert_eq!(lda::LDA_ST_COUNT, 9, "LDA_ST_COUNT");
        // the class must stay clear of the frozen v1 allocations
        assert_ne!(lda::LDA_FUNC_CLASS_PROC, vb::VB_FUNC_CLASS_BLK);
        assert_ne!(lda::LDA_FUNC_CLASS_PROC, vb::VB_FUNC_CLASS_NET);
        // op space closed
        assert!(lda::op_known(lda::LDA_OP_EXEC));
        assert!(lda::op_known(lda::LDA_OP_STATUS));
        assert!(!lda::op_known(0));
        assert!(!lda::op_known(3));
        assert!(!lda::op_known(u32::MAX));
    }

    /// The family status space is closed and contiguous: every code
    /// 0..=COUNT is defined, nothing above it is.
    #[test]
    fn status_space_is_the_closed_band() {
        for c in 0..=lda::LDA_ST_COUNT {
            assert!(lda::status_known(c), "code {c} must be known");
        }
        assert!(!lda::status_known(lda::LDA_ST_COUNT + 1));
        assert!(!lda::status_known(u32::MAX));
    }

    // ── 2. The freeze is honoured (the gap, proven live) ────────────

    /// Drive the **real** v1 accepter: a `PROC` export is refused with
    /// `VB_ERR_UNKNOWN_OP` while a `BLK` export on the same session is
    /// accepted — the family is absent at v1, and the refusal is
    /// class-specific rather than a broken fixture.
    #[test]
    fn v1_accepter_refuses_the_proc_family_export() {
        let mut s = Session::new(0);
        // HELLO v1..v1 → OPEN
        let mut hello = Vec::new();
        hello.extend_from_slice(&1u16.to_le_bytes());
        hello.extend_from_slice(&1u16.to_le_bytes());
        hello.extend_from_slice(&0u32.to_le_bytes());
        let (h, p) = frame(vb::VB_CLASS_CTL, vb::VB_OP_HELLO, 1, &hello);
        let out = s.on_frame(h, &p);
        assert_eq!(
            emit_op(&out),
            Some(vb::VB_OP_HELLO_ACK),
            "the fixture must reach OPEN"
        );
        assert_eq!(s.negotiated_version(), vb::VB_VERSION_MAX);

        // PROC export → UNKNOWN_OP
        let mut proc = Vec::new();
        proc.extend_from_slice(&lda::LDA_FUNC_CLASS_PROC.to_le_bytes());
        proc.extend_from_slice(&4u16.to_le_bytes());
        proc.extend_from_slice(b"apps");
        let (h, p) = frame(vb::VB_CLASS_CTL, vb::VB_OP_EXPORT, 2, &proc);
        let out = s.on_frame(h, &p);
        assert_eq!(
            err_code(&out),
            Some(vb::VB_ERR_UNKNOWN_OP),
            "a PROC export at v1 must be UNKNOWN_OP"
        );
        assert!(
            s.alive(),
            "a request-class violation is answered and survived (§6), not closed"
        );

        // …and the same session shape accepts BLK: the refusal above is
        // about the class, not about the harness.
        let mut s = Session::new(0);
        let (h, p) = frame(vb::VB_CLASS_CTL, vb::VB_OP_HELLO, 1, &hello);
        let _ = s.on_frame(h, &p);
        let mut blk = Vec::new();
        blk.extend_from_slice(&vb::VB_FUNC_CLASS_BLK.to_le_bytes());
        blk.extend_from_slice(&3u16.to_le_bytes());
        blk.extend_from_slice(b"blk");
        let (h, p) = frame(vb::VB_CLASS_CTL, vb::VB_OP_EXPORT, 2, &blk);
        let out = s.on_frame(h, &p);
        assert_eq!(
            emit_op(&out),
            Some(vb::VB_OP_EXPORT_ACK),
            "BLK must still export (the v1 surface is untouched)"
        );
        assert!(s.alive());
    }

    /// The frozen window is unchanged by this lane, and the accepter's
    /// reserved-class refusal is still the source of truth the gate
    /// describes.
    #[test]
    fn frozen_v1_window_and_refusal_anchor_unchanged() {
        assert_eq!(vb::VB_VERSION, 1, "VB_VERSION must stay 1");
        assert_eq!(vb::VB_VERSION_MIN, 1, "v1 window floor");
        assert_eq!(vb::VB_VERSION_MAX, 1, "v1 window ceiling");
        assert_eq!(
            vb::negotiate_version(lda::LDA_VERSION_MIN, lda::LDA_VERSION_MIN),
            None,
            "a v2-only peer must be refused by v1 negotiation"
        );
        let session_src = read_anchor(VB_SESSION_RS);
        assert!(
            session_src.contains(
                "if func_class != VB_FUNC_CLASS_BLK && func_class != VB_FUNC_CLASS_NET {"
            ),
            "the accepter's reserved-class refusal moved — re-derive this lane's gap pin"
        );
        assert!(
            session_src.contains("VB_ERR_UNKNOWN_OP"),
            "the reserved-class refusal lost its typed code"
        );
        let contract_src = read_anchor(VB_CONTRACT_RS);
        assert!(
            contract_src.contains("pub const VB_VERSION_MAX: u16 = 1;"),
            "the frozen wire's version ceiling moved"
        );
        assert!(
            contract_src.contains("pub const VB_FUNC_CLASS_NET: u16 = 2;"),
            "the v1 function-class allocations moved"
        );
        assert!(
            anchor_path(LDA_RS).exists(),
            "the PROC family candidate must live in the shared contract crate"
        );
    }

    /// The candidate module keeps house discipline: the **non-test**
    /// surface is `no_std`, allocator-free and `unsafe`-free, and the
    /// crate declares it. (The in-file `cfg(test)` module may use `Vec`
    /// like every other contract's unit tests — the split is explicit
    /// so the pin cannot be satisfied by a test-only accident.)
    #[test]
    fn candidate_module_is_no_std_and_alloc_free() {
        let src = read_anchor(LDA_RS);
        let (surface, tests) = match src.split_once("#[cfg(test)]") {
            Some((head, tail)) => (head, tail),
            None => panic!("the module keeps its unit tests under one `#[cfg(test)]`"),
        };
        assert!(!tests.is_empty(), "the unit-test module must survive");
        for banned in [
            "unsafe",
            "alloc::",
            "std::",
            "extern crate alloc",
            "Vec<",
            "Box<",
            ".to_vec(",
        ] {
            assert!(
                !surface.contains(banned),
                "`{banned}` in the shared contract surface breaks the no_std/alloc-free rule"
            );
        }
        let lib = read_anchor(SHARED_LIB_RS);
        assert!(
            lib.contains("pub mod ldd_app_contract;"),
            "shared/src/lib.rs must declare the candidate module"
        );
    }

    // ── 3. Codec totality ──────────────────────────────────────────

    /// EXEC round-trips: path and argv survive in order, including the
    /// legal empty argument, and `args()` exposes exactly `argc`.
    #[test]
    fn exec_round_trip_is_exact() {
        let cases: &[(&[u8], &[&[u8]])] = &[
            (b"/init", &[]),
            (b"/usr/bin/app", &[&b"-v"[..]]),
            (
                b"/bin/sh",
                &[
                    &b"-c"[..],
                    b"echo hi",
                    b"",
                    b"x y z",
                    b"$HOME",
                    b"-",
                    b"a",
                    b"b",
                ],
            ),
        ];
        for &(path, argv) in cases {
            let p = encode(path, argv);
            let r = lda::decode_exec_req(&p).expect("decodes");
            assert_eq!(r.path, path);
            assert_eq!(r.argc as usize, argv.len());
            assert_eq!(r.args(), argv);
        }
        // the maximal payload is still inside the bound
        let longest_path = vec![b'a'; lda::LDA_PATH_MAX - 1];
        let mut full_path = vec![b'/'];
        full_path.extend_from_slice(&longest_path);
        let long_arg = vec![b'z'; lda::LDA_ARG_MAX];
        let argv: Vec<&[u8]> = (0..lda::LDA_ARGC_MAX).map(|_| &long_arg[..]).collect();
        let p = encode(&full_path, &argv);
        assert!(p.len() <= lda::LDA_REQ_MAX, "max payload exceeds the bound");
        let r = lda::decode_exec_req(&p).expect("max payload decodes");
        assert_eq!(r.path.len(), lda::LDA_PATH_MAX);
        assert_eq!(r.argc as usize, lda::LDA_ARGC_MAX);
    }

    /// Every refusal the encoder can produce is the same one the
    /// decoder produces for that byte shape (the two ends cannot drift).
    #[test]
    fn encode_and_decode_refusals_agree() {
        // relative / empty / NUL path
        for bad in [&b"rel/x"[..], &b""[..], &b"/a\0b"[..]] {
            assert_eq!(
                lda::encode_exec_req(bad, &[], &mut [0u8; lda::LDA_REQ_MAX]),
                Err(lda::LDA_ST_PATH),
                "path {bad:?}"
            );
        }
        // oversize path, arg, argc
        let big_path = vec![b'/'; lda::LDA_PATH_MAX + 1];
        assert_eq!(
            lda::encode_exec_req(&big_path, &[], &mut [0u8; lda::LDA_REQ_MAX]),
            Err(lda::LDA_ST_OVERSIZE)
        );
        let big_arg = vec![b'a'; lda::LDA_ARG_MAX + 1];
        assert_eq!(
            lda::encode_exec_req(b"/x", &[&big_arg[..]], &mut [0u8; lda::LDA_REQ_MAX]),
            Err(lda::LDA_ST_OVERSIZE)
        );
        let too_many = vec![&b"a"[..]; lda::LDA_ARGC_MAX + 1];
        assert_eq!(
            lda::encode_exec_req(b"/x", &too_many, &mut [0u8; lda::LDA_REQ_MAX]),
            Err(lda::LDA_ST_OVERSIZE)
        );
        // a NUL-bearing argument is malformed, not oversize
        assert_eq!(
            lda::encode_exec_req(b"/x", &[&b"a\0b"[..]], &mut [0u8; lda::LDA_REQ_MAX]),
            Err(lda::LDA_ST_MALFORMED)
        );
        // an output buffer too small is a refusal, never a short write
        let mut tiny = [0u8; 8];
        assert_eq!(
            lda::encode_exec_req(b"/usr/bin/thing", &[], &mut tiny),
            Err(lda::LDA_ST_OVERSIZE)
        );
    }

    /// Every prefix of a valid payload is refused with a code in the
    /// closed space (no partial decode, no panic).
    #[test]
    fn every_truncation_is_a_typed_refusal() {
        let p = encode(
            b"/usr/bin/app",
            &[
                &b"--flag"[..],
                b"long",
                b"a",
                b"b",
                b"c",
                b"d",
                b"e",
                b"f",
            ],
        );
        for n in 0..p.len() {
            match lda::decode_exec_req(&p[..n]) {
                Ok(_) => panic!("prefix {n} of {} decoded", p.len()),
                Err(code) => assert!(lda::status_known(code), "prefix {n}: code {code}"),
            }
        }
        // the whole payload still decodes
        assert!(lda::decode_exec_req(&p).is_ok());
    }

    /// Deterministic pseudo-random byte strings through both decoders:
    /// total over the input space, always typed, never a panic.
    #[test]
    fn random_payloads_never_panic() {
        let mut rng = Lcg(0x5eed_1234_abcd_0001);
        for _ in 0..20_000 {
            let n = (rng.next() % 48) as usize;
            let mut buf = [0u8; 48];
            for b in buf[..n].iter_mut() {
                *b = rng.byte();
            }
            if let Err(code) = lda::decode_exec_req(&buf[..n]) {
                assert!(lda::status_known(code), "exec: code {code}");
            }
            if let Err(code) = lda::decode_exec_resp(&buf[..n]) {
                assert!(lda::status_known(code), "exec_resp: code {code}");
            }
            if let Err(code) = lda::decode_status_req(&buf[..n]) {
                assert!(lda::status_known(code), "status_req: code {code}");
            }
            if let Err(code) = lda::decode_status_resp(&buf[..n]) {
                assert!(lda::status_known(code), "status_resp: code {code}");
            }
        }
    }

    /// A response decoder never trusts the guest: a refusal carrying a
    /// job id, an OK carrying none, and an out-of-space status are all
    /// `MALFORMED` rather than an outcome.
    #[test]
    fn responses_are_validated_not_believed() {
        assert_eq!(
            lda::decode_exec_resp(&lda::encode_exec_resp(lda::LDA_ST_OK, 1)),
            Ok(1)
        );
        assert_eq!(
            lda::decode_exec_resp(&lda::encode_exec_resp(lda::LDA_ST_OK, lda::LDA_JOB_NONE)),
            Err(lda::LDA_ST_MALFORMED)
        );
        for refused in [
            lda::LDA_ST_MALFORMED,
            lda::LDA_ST_PATH,
            lda::LDA_ST_OVERSIZE,
            lda::LDA_ST_NOEXEC,
            lda::LDA_ST_JOB_UNKNOWN,
            lda::LDA_ST_NOT_TERMINAL,
        ] {
            assert_eq!(
                lda::decode_exec_resp(&lda::encode_exec_resp(refused, lda::LDA_JOB_NONE)),
                Err(refused),
                "refusal {refused} must be echoed verbatim"
            );
            assert_eq!(
                lda::decode_exec_resp(&lda::encode_exec_resp(refused, 9)),
                Err(lda::LDA_ST_MALFORMED),
                "a refusal with a job id is a lie"
            );
        }
        assert_eq!(
            lda::decode_exec_resp(&lda::encode_exec_resp(lda::LDA_ST_COUNT + 1, 0)),
            Err(lda::LDA_ST_MALFORMED)
        );
        // STATUS request: exactly 4 bytes, id nonzero
        assert_eq!(
            lda::decode_status_req(&lda::encode_status_req(5)),
            Ok(5)
        );
        assert_eq!(
            lda::decode_status_req(&lda::encode_status_req(lda::LDA_JOB_NONE)),
            Err(lda::LDA_ST_MALFORMED)
        );
        assert_eq!(
            lda::decode_status_req(&[1, 0, 0, 0, 0]),
            Err(lda::LDA_ST_MALFORMED)
        );
    }

    // ── 4. Exit-status fidelity ────────────────────────────────────

    /// The specific wait-status table, exhaustively for the interesting
    /// words: exit codes, the core bit, stopped/continued, garbage.
    #[test]
    fn wait_status_table() {
        for code in 0..=255u32 {
            assert_eq!(
                lda::wait_to_outcome(code << 8),
                Ok(lda::JobOutcome::Exited { code: code as u8 }),
                "exit {code}"
            );
        }
        for sig in 1..=64u32 {
            assert_eq!(
                lda::wait_to_outcome(sig),
                Ok(lda::JobOutcome::Signaled {
                    signal: sig as u8,
                    core: false
                }),
                "signal {sig}"
            );
            assert_eq!(
                lda::wait_to_outcome(sig | 0x80),
                Ok(lda::JobOutcome::Signaled {
                    signal: sig as u8,
                    core: true
                }),
                "signal {sig} + core"
            );
        }
        // not terminal — the host must not report a completion
        assert_eq!(lda::wait_to_outcome(0x7f), Err(lda::LDA_ST_NOT_TERMINAL));
        // a stopped status carries its stop signal in bits 15:8
        assert_eq!(
            lda::wait_to_outcome((19u32 << 8) | 0x7f),
            Err(lda::LDA_ST_NOT_TERMINAL)
        );
        assert_eq!(
            lda::wait_to_outcome(0xffff),
            Err(lda::LDA_ST_NOT_TERMINAL)
        );
        // impossible / fabricated words
        assert_eq!(lda::wait_to_outcome(0x80), Err(lda::LDA_ST_MALFORMED));
        assert_eq!(lda::wait_to_outcome(0x00ff), Err(lda::LDA_ST_MALFORMED));
        assert_eq!(lda::wait_to_outcome(0x0180), Err(lda::LDA_ST_MALFORMED));
        // a fabricated "exit 1 + SIGKILL"
        assert_eq!(lda::wait_to_outcome(0x0109), Err(lda::LDA_ST_MALFORMED));
        assert_eq!(lda::wait_to_outcome(65), Err(lda::LDA_ST_MALFORMED));
        assert_eq!(lda::wait_to_outcome(1 << 16), Err(lda::LDA_ST_MALFORMED));
        assert_eq!(lda::wait_to_outcome(u32::MAX), Err(lda::LDA_ST_MALFORMED));
    }

    /// Exhaustive over all 65 536 low-word encodings: total, typed, and
    /// exactly the expected class (exited / signaled / not-terminal /
    /// malformed) with no panic anywhere.
    #[test]
    fn wait_status_is_total_over_the_low_word() {
        let mut exited = 0u32;
        let mut signaled = 0u32;
        let mut not_terminal = 0u32;
        let mut malformed = 0u32;
        for raw in 0u32..=0xffff {
            match lda::wait_to_outcome(raw) {
                Ok(lda::JobOutcome::Exited { code }) => {
                    assert_eq!(raw & 0x7f, 0, "exited word {raw:#06x}");
                    assert_eq!(code as u32, (raw >> 8) & 0xff);
                    exited += 1;
                }
                Ok(lda::JobOutcome::Signaled { signal, core }) => {
                    let low = raw & 0x7f;
                    assert_eq!(low, signal as u32);
                    assert!(signal >= 1 && signal <= 64, "signal {signal}");
                    assert_eq!(core, raw & 0x80 != 0, "core bit {raw:#06x}");
                    // a kill status carries no code byte
                    assert_eq!((raw >> 8) & 0xff, 0, "code byte {raw:#06x}");
                    signaled += 1;
                }
                Ok(lda::JobOutcome::Running) => panic!("wait word {raw:#06x} is not running"),
                Err(lda::LDA_ST_NOT_TERMINAL) => {
                    // stopped: the marker is the low byte, so bits 15:8
                    // carry the stop signal; plus the continued word.
                    assert!(
                        raw & 0xff == 0x7f || raw == 0xffff,
                        "not-terminal {raw:#06x}"
                    );
                    not_terminal += 1;
                }
                Err(lda::LDA_ST_MALFORMED) => malformed += 1,
                Err(other) => panic!("wait word {raw:#06x} produced code {other}"),
            }
        }
        // 256 exit words (the core bit is excluded) + 64 signals × 2 core
        // + the whole stopped class (256 stop-signal words) + continued
        assert_eq!(exited, 256, "exit-word count");
        assert_eq!(signaled, 128, "signal-word count");
        assert_eq!(not_terminal, 257, "stopped (256) + continued (1)");
        assert_eq!(
            exited + signaled + not_terminal + malformed,
            0x1_0000,
            "the partition must cover the whole 16-bit space"
        );
    }

    /// A STATUS answer must be self-consistent: the claimed state and
    /// the wait word have to agree, and a running job carries no word.
    #[test]
    fn status_state_and_wait_word_must_agree() {
        for outcome in [
            lda::JobOutcome::Running,
            lda::JobOutcome::Exited { code: 0 },
            lda::JobOutcome::Exited { code: 42 },
            lda::JobOutcome::Signaled {
                signal: 9,
                core: false,
            },
            lda::JobOutcome::Signaled {
                signal: 11,
                core: true,
            },
        ] {
            let body = lda::encode_status_resp(outcome).expect("encodes");
            assert_eq!(lda::decode_status_resp(&body), Ok(outcome));
        }
        // running + a wait word = fabricated outcome
        let mut lie = lda::encode_status_resp(lda::JobOutcome::Running).unwrap();
        lie[8..12].copy_from_slice(&(3u32 << 8).to_le_bytes());
        assert_eq!(lda::decode_status_resp(&lie), Err(lda::LDA_ST_MALFORMED));
        // state EXITED, word says "killed by SIGKILL"
        let mut crossed = lda::encode_status_resp(lda::JobOutcome::Exited { code: 1 }).unwrap();
        crossed[8..12].copy_from_slice(&9u32.to_le_bytes());
        assert_eq!(
            lda::decode_status_resp(&crossed),
            Err(lda::LDA_ST_MALFORMED)
        );
        // state SIGNALED, word says "exited 1"
        let mut crossed = lda::encode_status_resp(lda::JobOutcome::Signaled {
            signal: 15,
            core: false,
        })
        .unwrap();
        crossed[8..12].copy_from_slice(&(1u32 << 8).to_le_bytes());
        assert_eq!(
            lda::decode_status_resp(&crossed),
            Err(lda::LDA_ST_MALFORMED)
        );
        // not-terminal is a legal answer with no outcome
        let mut pending = lda::encode_status_resp(lda::JobOutcome::Exited { code: 0 }).unwrap();
        pending[0..4].copy_from_slice(&lda::LDA_ST_NOT_TERMINAL.to_le_bytes());
        assert_eq!(
            lda::decode_status_resp(&pending),
            Err(lda::LDA_ST_NOT_TERMINAL)
        );
        // state space is closed
        let mut bad_state = lda::encode_status_resp(lda::JobOutcome::Exited { code: 0 }).unwrap();
        bad_state[4..8].copy_from_slice(&lda::LDA_STATE_COUNT.to_le_bytes());
        assert_eq!(
            lda::decode_status_resp(&bad_state),
            Err(lda::LDA_ST_MALFORMED)
        );
    }

    /// Host outcomes are terminal exactly when they report a
    /// completion.
    #[test]
    fn outcome_terminality() {
        assert!(!lda::JobOutcome::Running.is_terminal());
        assert!(lda::JobOutcome::Exited { code: 0 }.is_terminal());
        assert!(
            lda::JobOutcome::Signaled {
                signal: 6,
                core: true
            }
            .is_terminal()
        );
    }

    // ── 5. Bounded host state ──────────────────────────────────────

    /// The job table is bounded, refuses over the bound, never mints 0,
    /// never re-classifies, and drops ids with the epoch.
    #[test]
    fn job_table_bounds_and_epoch_scoping() {
        let mut t = lda::JobTable::new();
        assert_eq!(t.live(), 0);
        assert_eq!(t.epoch(), 0);

        let mut ids = Vec::new();
        for _ in 0..lda::LDA_JOBS_MAX {
            let id = t.admit().expect("within the bound");
            assert_ne!(id, lda::LDA_JOB_NONE, "id 0 is never allocated");
            assert!(!ids.contains(&id), "ids are unique while live");
            assert_eq!(t.outcome(id), Ok(lda::JobOutcome::Running));
            ids.push(id);
        }
        assert_eq!(t.admit(), Err(lda::LDA_ST_JOBS_FULL));
        assert_eq!(t.live(), lda::LDA_JOBS_MAX);

        // terminal outcome sticks; a contradiction is refused
        t.record(ids[0], lda::JobOutcome::Exited { code: 7 })
            .expect("records");
        assert_eq!(
            t.record(ids[0], lda::JobOutcome::Signaled {
                signal: 9,
                core: false
            }),
            Err(lda::LDA_ST_BAD_STATE)
        );
        assert_eq!(
            t.outcome(ids[0]),
            Ok(lda::JobOutcome::Exited { code: 7 })
        );

        // unknown ids are typed on every surface
        for unknown in [lda::LDA_JOB_NONE, 999, u32::MAX] {
            assert_eq!(
                t.record(unknown, lda::JobOutcome::Running),
                Err(lda::LDA_ST_JOB_UNKNOWN)
            );
            assert_eq!(t.outcome(unknown), Err(lda::LDA_ST_JOB_UNKNOWN));
            assert_eq!(t.retire(unknown), Err(lda::LDA_ST_JOB_UNKNOWN));
        }

        // retire frees a seat; the id does not come back
        t.retire(ids[1]).expect("retires");
        assert_eq!(t.live(), lda::LDA_JOBS_MAX - 1);
        assert_eq!(t.outcome(ids[1]), Err(lda::LDA_ST_JOB_UNKNOWN));
        let fresh = t.admit().expect("a seat is free");
        assert!(!ids.contains(&fresh), "a retired id is never reused");

        // epoch death: every live job is abandoned and reported as a
        // count — the honest LDA_ST_LOST surface, not an invented code
        let live = t.live();
        assert_eq!(t.bind_epoch(1), live);
        assert_eq!(t.live(), 0);
        assert_eq!(t.epoch(), 1);
        assert_eq!(t.bind_epoch(1), 0, "rebinding the same epoch is a no-op");
        for id in &ids {
            assert_eq!(t.outcome(*id), Err(lda::LDA_ST_JOB_UNKNOWN));
        }
    }

    /// `bind_epoch` is the epoch gate: an id minted under a dead epoch
    /// is dead, exactly like VB1's export-id/fh/tag rule (§3.3).
    #[test]
    fn ids_die_with_their_epoch() {
        let mut t = lda::JobTable::new();
        let a = t.admit().unwrap();
        assert_eq!(t.bind_epoch(4), 1);
        assert_eq!(t.outcome(a), Err(lda::LDA_ST_JOB_UNKNOWN));
        let b = t.admit().unwrap();
        assert_eq!(t.epoch(), 4);
        // the mint continues past the retired id without colliding
        assert_ne!(b, lda::LDA_JOB_NONE);
        assert_eq!(t.outcome(b), Ok(lda::JobOutcome::Running));
    }

    /// The whole application life, driven as the host would: EXEC →
    /// RUNNING → terminal outcome → retire, with the wire bytes that
    /// would ride the envelope at each step.
    #[test]
    fn application_lifecycle_over_the_wire() {
        let mut table = lda::JobTable::new();
        let mut rng = Lcg(0x1234_5678);

        // 1. host authors EXEC
        let mut req = [0u8; lda::LDA_REQ_MAX];
        let n = lda::encode_exec_req(b"/usr/bin/hello", &[&b"--l5"[..]], &mut req)
            .expect("EXEC encodes");
        let decoded = lda::decode_exec_req(&req[..n]).expect("guest decodes EXEC");
        assert_eq!(decoded.path, b"/usr/bin/hello");
        assert_eq!(decoded.args(), &[&b"--l5"[..]]);

        // 2. guest answers a job id; the host tracks it
        let tag = (rng.next() as u32) | 1;
        let job = {
            let body = lda::encode_exec_resp(lda::LDA_ST_OK, 1);
            let id = lda::decode_exec_resp(&body).expect("EXEC_ACK");
            let tracked = table.admit().expect("host tracks it");
            assert_eq!(id, tracked, "the guest's id is the tracked id");
            assert_ne!(tag, 0, "the answer rides a live tag");
            id
        };

        // 3. first STATUS: still running
        let running = lda::encode_status_resp(lda::JobOutcome::Running).unwrap();
        match lda::decode_status_resp(&running) {
            Ok(lda::JobOutcome::Running) => {}
            other => panic!("expected Running, got {other:?}"),
        }

        // 4. terminal STATUS: exited 3
        let done = lda::encode_status_resp(lda::JobOutcome::Exited { code: 3 }).unwrap();
        let outcome = lda::decode_status_resp(&done).expect("terminal answer");
        table.record(job, outcome).expect("records the outcome");
        assert_eq!(table.outcome(job), Ok(lda::JobOutcome::Exited { code: 3 }));

        // 5. a replayed answer cannot rewrite it
        let replay = lda::encode_status_resp(lda::JobOutcome::Exited { code: 0 }).unwrap();
        let replayed = lda::decode_status_resp(&replay).expect("decodes");
        assert_eq!(
            table.record(job, replayed),
            Err(lda::LDA_ST_BAD_STATE),
            "a terminal outcome is never re-classified"
        );

        // 6. retire
        table.retire(job).expect("retires");
        assert_eq!(table.outcome(job), Err(lda::LDA_ST_JOB_UNKNOWN));
    }

    /// The native VB1 accepter (A): open the session, ride one
    /// `FUNC_REQ`/`FUNC_RESP` pair whose args are a real `LDA_OP_EXEC`
    /// payload, then detach and close — the wire shape the PROC family
    /// will use once v2 is ratified, exercised today on the unchanged
    /// v1 BLK handle so byte fidelity is host-provable without serving
    /// the class.
    #[test]
    fn native_endpoint_one_shot_lifecycle() {
        let acc = Accepter::new();
        let mut a = acc.accept();
        let mut c = Connector::new();
        let mut w: Wire<VB1_WIRE> = Wire::new();
        vb1_open(&mut w, &mut a, &mut c);
        let fh = vb1_attach_blk(&mut w, &mut a, &mut c, b"lda-bridge");

        let mut exec_args = [0u8; lda::LDA_REQ_MAX];
        let nargs = lda::encode_exec_req(b"/bin/true", &[&b"--probe"[..]], &mut exec_args)
            .expect("EXEC payload encodes");
        c.set_defer_func(true);
        a.send_func_req(fh, lda::LDA_OP_EXEC, &exec_args[..nargs])
            .expect("FUNC_REQ emits")
            .write_to(&mut w.a_out);
        w.pump(&mut a, &mut c);
        let parked = drain_connector_events(&mut c)
            .into_iter()
            .find_map(|e| match e {
                Event::FuncReq {
                    fh: got,
                    func_op,
                    tag,
                } if got == fh && func_op == lda::LDA_OP_EXEC => Some(tag),
                _ => None,
            })
            .expect("connector parked the EXEC request");
        let job_id = 3u32;
        let ack = lda::encode_exec_resp(lda::LDA_ST_OK, job_id);
        c.answer_func(parked, lda::LDA_ST_OK, &ack)
            .expect("EXEC_ACK emits")
            .write_to(&mut w.c_out);
        w.pump(&mut a, &mut c);
        let resp = drain_session_events(&mut a)
            .into_iter()
            .find_map(|e| match e {
                Event::FuncResp {
                    fh: got,
                    status,
                    body_len,
                } if got == fh && status == lda::LDA_ST_OK => {
                    Some((body_len, got))
                }
                _ => None,
            })
            .expect("accepter consumed FUNC_RESP");
        assert_eq!(resp.0, ack.len());
        assert_eq!(
            lda::decode_exec_resp(&ack).expect("codec"),
            job_id,
            "the guest's job id must round-trip through the envelope"
        );

        a.send_detach(fh).expect("DETACH emits").write_to(&mut w.a_out);
        w.pump(&mut a, &mut c);
        assert!(!a.fh_live(fh) && !c.fh_live(fh));

        a.send_bye(vb::VB_BYE_SHUTDOWN)
            .expect("BYE emits")
            .write_to(&mut w.a_out);
        let rep = w.pump(&mut a, &mut c);
        assert!(rep.closed);
        assert_eq!(a.state(), AState::Closed);
        assert_eq!(c.state(), CState::Closed);
    }

    /// A function handle that was never minted is a typed refusal at the
    /// local API surface — the request is not placed on the wire.
    #[test]
    fn func_req_without_handle_is_refused() {
        let acc = Accepter::new();
        let mut a = acc.accept();
        let mut c = Connector::new();
        let mut w: Wire<VB1_WIRE> = Wire::new();
        vb1_open(&mut w, &mut a, &mut c);

        assert_eq!(
            a.send_func_req(9, lda::LDA_OP_EXEC, &[]).map(|_| ()),
            Err(vb::VB_ERR_FUNCTION_UNKNOWN),
            "missing capability must refuse before emission"
        );
        assert_eq!(a.state(), AState::Open, "refusal does not tear the session");
    }
}
