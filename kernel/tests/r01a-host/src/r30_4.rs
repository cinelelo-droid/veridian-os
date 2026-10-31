//! Phase 30.4 (p30/a-vbridge): the `vbridge` VB1 frozen wire contract —
//! `kernel/docs/VBRIDGE-CONTRACT.md` drafted PROPOSED for architect
//! ratification (P30-R8; DQ-LDD-1's recorded disposition — versioned,
//! frozen at R0.12, never a `vmm`-private protocol), backed by
//! `shared/src/vbridge_contract.rs` additive consts + a total codec.
//!
//! Pins (plan 30.4 evidence row):
//!
//! * **No phantom names** — every `SYS_*` and `VB_*` token the contract
//!   cites resolves to a real `pub const`/`pub fn`/`pub struct` under
//!   `shared/src/`; the codec symbols the doc names exist.
//! * **Encode/decode round-trip totality** — the mounted module's
//!   `encode_header`/`decode_header` round-trip every (class, op) in
//!   `VB_OPS_V1`; the op-space predicates (`op_known`, `op_min_payload`,
//!   `validate_frame`) are total and fail typed on every hole.
//! * **ERR taxonomy completeness** — the doc's §6 table and the .rs
//!   `VB_ERR_*` surface are bijective; codes are the closed contiguous
//!   space `1..=VB_ERR_COUNT`.
//! * **Version-negotiate semantics** — `negotiate_version` returns
//!   `Some(1)` exactly on overlap, `None` on disjoint/unknown windows;
//!   the doc binds `None` to `VB_ERR_UNSUPPORTED_VERSION`, never silent.
//! * **Doc shape** — PROPOSED (never self-ratified), the freeze +
//!   version claims, the AF_VSOCK-over-virtio-vsock binding, the op-set
//!   v1 table, EN-03 hostility clauses in both directions, the DQ-VB
//!   question rows standing open for the architect.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::vbridge_contract as vb;
    use std::collections::BTreeSet;

    const DOC: &str = "kernel/docs/VBRIDGE-CONTRACT.md";
    const CONTRACT_RS: &str = "shared/src/vbridge_contract.rs";

    /// Collect `PREFIX[A-Z0-9_]*` tokens cited in `src`.
    fn tokens_prefixed(src: &str, prefix: &str) -> BTreeSet<String> {
        let b = src.as_bytes();
        let p = prefix.as_bytes();
        let mut out = BTreeSet::new();
        let mut i = 0;
        while i + p.len() <= b.len() {
            if &b[i..i + p.len()] == p {
                let start = i;
                i += p.len();
                while i < b.len()
                    && (b[i].is_ascii_uppercase() || b[i].is_ascii_digit() || b[i] == b'_')
                {
                    i += 1;
                }
                let tok = &src[start..i];
                if tok != prefix {
                    out.insert(tok.to_string());
                }
            } else {
                i += 1;
            }
        }
        out
    }

    /// Concatenated `shared/src/*.rs` — the const/fn universe (the*/
    /// r29_1 phantom-door scan shape).
    fn shared_sources() -> String {
        let dir = crate::source_pins::repo_root().join("shared/src");
        let mut hay = String::new();
        for ent in std::fs::read_dir(&dir)
            .unwrap_or_else(|_| panic!("shared/src unreadable at {}", dir.display()))
        {
            let p = ent.unwrap().path();
            if p.extension().map(|e| e == "rs").unwrap_or(false) {
                hay.push_str(&std::fs::read_to_string(&p).unwrap());
            }
        }
        hay
    }

    /// `pub const NAME` / `pub const fn NAME` / `pub fn NAME` /
    /// `pub struct NAME` declarations found in `src`.
    fn declared_in(src: &str, name: &str) -> bool {
        src.contains(&format!("const {name}"))
            || src.contains(&format!("fn {name}"))
            || src.contains(&format!("struct {name}"))
    }

    // ── No phantom names ────────────────────────────────────────────

    /// Every `VB_*` const the contract cites resolves in
    /// `shared/src/vbridge_contract.rs`; every `SYS_*` name it cites
    /// resolves somewhere in `shared/` (r29_1's no-phantom-door rule).
    #[test]
    fn every_cited_name_resolves_in_shared() {
        let doc = read_anchor(DOC);
        let contract = read_anchor(CONTRACT_RS);
        let shared = shared_sources();
        let mut cited_sys = 0usize;
        let mut cited_vb = 0usize;
        for tok in tokens_prefixed(&doc, "SYS_") {
            cited_sys += 1;
            assert!(
                declared_in(&shared, &tok),
                "contract cites {tok}, but no `pub const {tok}` exists in shared/src — phantom door"
            );
        }
        for tok in tokens_prefixed(&doc, "VB_") {
            cited_vb += 1;
            assert!(
                declared_in(&contract, &tok),
                "contract cites {tok}, but it is not declared in vbridge_contract.rs"
            );
        }
        assert!(cited_sys > 0, "contract §1 must cite real SYS_* doors");
        assert!(cited_vb > 30, "contract must cite its own consts");
        // The codec symbols named in the text exist and are real code.
        for f in [
            "decode_header",
            "encode_header",
            "op_known",
            "op_min_payload",
            "negotiate_version",
        ] {
            assert!(
                contract.contains(&format!("fn {f}")),
                "contract names {f}, but vbridge_contract.rs has no such fn"
            );
        }
    }

    // ── Encode/decode totality ──────────────────────────────────────

    /// Every (class, op) in the closed v1 table round-trips through the
    /// real codec: encode a header at each op's minimum payload and at a
    /// nonzero payload, decode, and get the identical header back. The
    /// wire byte layout is pinned field-for-field.
    #[test]
    fn header_codec_round_trips_every_op() {
        assert_eq!(vb::VB_OPS_V1.len(), 15, "v1 op table: 13 CTL + 2 FUNC");
        let mut seen = BTreeSet::new();
        for &(class, op) in vb::VB_OPS_V1 {
            assert!(seen.insert((class, op)), "op table has a duplicate");
            let min = vb::op_min_payload(class, op)
                .unwrap_or_else(|| panic!("table entry ({class},{op}) has no min payload"));
            for len in [min, min.max(64)] {
                let h = vb::VbHeader {
                    len,
                    class,
                    op,
                    tag: 0xA5A5_0001,
                };
                let bytes = vb::encode_header(&h);
                assert_eq!(&bytes[0..4], b"VB1\0", "magic must be the wire bytes VB1\\0");
                assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), len);
                assert_eq!(u16::from_le_bytes(bytes[8..10].try_into().unwrap()), class);
                assert_eq!(u16::from_le_bytes(bytes[10..12].try_into().unwrap()), op);
                assert_eq!(u32::from_le_bytes(bytes[12..16].try_into().unwrap()), h.tag);
                assert_eq!(vb::decode_header(&bytes), Ok(h));
                assert_eq!(vb::validate_frame(&h), Ok(()));
            }
        }
    }

    /// Decode/validate are total: every ill-formed input lands a named
    /// ERR code — bad magic → MALFORMED, len past the bound → OVERSIZE,
    /// unknown class → UNKNOWN_CLASS, unknown op → UNKNOWN_OP, short
    /// payload → MALFORMED. Nothing panics, nothing is silently Ok.
    #[test]
    fn decode_failures_are_typed_total() {
        // Bad magic.
        let mut bad = vb::encode_header(&vb::VbHeader {
            len: 0,
            class: vb::VB_CLASS_CTL,
            op: vb::VB_OP_BYE_ACK,
            tag: 1,
        });
        bad[0] = b'X';
        assert_eq!(vb::decode_header(&bad), Err(vb::VB_ERR_MALFORMED));
        // Oversize and the boundary on either side.
        let over = vb::encode_header(&vb::VbHeader {
            len: vb::VB_MAX_PAYLOAD + 1,
            class: vb::VB_CLASS_CTL,
            op: vb::VB_OP_BYE_ACK,
            tag: 1,
        });
        assert_eq!(vb::decode_header(&over), Err(vb::VB_ERR_OVERSIZE));
        let at_max = vb::encode_header(&vb::VbHeader {
            len: vb::VB_MAX_PAYLOAD,
            class: vb::VB_CLASS_CTL,
            op: vb::VB_OP_BYE_ACK,
            tag: 1,
        });
        assert!(vb::decode_header(&at_max).is_ok());
        assert_eq!(vb::VB_MAX_FRAME, vb::VB_HDR_LEN + vb::VB_MAX_PAYLOAD as usize);
        // Unknown class / unknown op / short payload — typed, never silent.
        for class in [2u16, 0xFFFF] {
            let h = vb::VbHeader {
                len: 0,
                class,
                op: 0,
                tag: 1,
            };
            assert!(!vb::op_known(class, 0));
            assert_eq!(vb::op_min_payload(class, 0), None);
            assert_eq!(vb::validate_frame(&h), Err(vb::VB_ERR_UNKNOWN_CLASS));
        }
        for op in [0u16, 0x000E, 0xFFFF] {
            let h = vb::VbHeader {
                len: 0,
                class: vb::VB_CLASS_CTL,
                op,
                tag: 1,
            };
            assert!(!vb::op_known(vb::VB_CLASS_CTL, op));
            assert_eq!(vb::validate_frame(&h), Err(vb::VB_ERR_UNKNOWN_OP));
        }
        let short = vb::VbHeader {
            len: 3, // HELLO needs 8
            class: vb::VB_CLASS_CTL,
            op: vb::VB_OP_HELLO,
            tag: 1,
        };
        assert_eq!(vb::validate_frame(&short), Err(vb::VB_ERR_MALFORMED));
    }

    // ── ERR taxonomy completeness ───────────────────────────────────

    /// The doc's §6 surface and the consts file's `VB_ERR_*` surface are
    /// bijective: every code the doc names exists, and no code exists
    /// the doc does not name. Codes are the closed space 1..=VB_ERR_COUNT.
    #[test]
    fn err_taxonomy_bijective_and_closed() {
        let doc = read_anchor(DOC);
        let contract = read_anchor(CONTRACT_RS);
        let doc_codes = tokens_prefixed(&doc, "VB_ERR_");
        let rs_codes = tokens_prefixed(&contract, "VB_ERR_");
        assert_eq!(
            doc_codes, rs_codes,
            "doc §6 and vbridge_contract.rs VB_ERR_* surfaces diverge"
        );
        let codes = [
            vb::VB_ERR_MALFORMED,
            vb::VB_ERR_UNSUPPORTED_VERSION,
            vb::VB_ERR_UNKNOWN_CLASS,
            vb::VB_ERR_UNKNOWN_OP,
            vb::VB_ERR_BAD_STATE,
            vb::VB_ERR_OVERSIZE,
            vb::VB_ERR_FUNCTION_UNKNOWN,
            vb::VB_ERR_FUNCTION_BUSY,
            vb::VB_ERR_REQ_UNKNOWN,
            vb::VB_ERR_INFLIGHT_FULL,
            vb::VB_ERR_FAULT,
        ];
        assert_eq!(codes.len() as u32, vb::VB_ERR_COUNT);
        let set: BTreeSet<u32> = codes.iter().copied().collect();
        assert_eq!(set.len() as u32, vb::VB_ERR_COUNT, "ERR codes must be distinct");
        assert_eq!(set.iter().copied().collect::<Vec<_>>(), (1..=vb::VB_ERR_COUNT).collect::<Vec<_>>());
        // Every named code is asserted in the doc's taxonomy table.
        for name in [
            "VB_ERR_MALFORMED",
            "VB_ERR_UNSUPPORTED_VERSION",
            "VB_ERR_UNKNOWN_CLASS",
            "VB_ERR_UNKNOWN_OP",
            "VB_ERR_BAD_STATE",
            "VB_ERR_OVERSIZE",
            "VB_ERR_FUNCTION_UNKNOWN",
            "VB_ERR_FUNCTION_BUSY",
            "VB_ERR_REQ_UNKNOWN",
            "VB_ERR_INFLIGHT_FULL",
            "VB_ERR_FAULT",
        ] {
            assert!(doc.contains(name), "doc §6 missing {name}");
        }
    }

    // ── Version-negotiate semantics ─────────────────────────────────

    /// `negotiate_version` is the contract's typed negotiation: overlap
    /// → `Some(greatest common)`, disjoint or unknown windows → `None`,
    /// which the doc binds to `VB_ERR_UNSUPPORTED_VERSION` + close —
    /// never a silent fallback to a version nobody offered.
    #[test]
    fn version_negotiate_unknown_is_typed_err() {
        assert_eq!(vb::VB_VERSION_MIN, 1);
        assert_eq!(vb::VB_VERSION_MAX, 1);
        assert_eq!(vb::negotiate_version(1, 1), Some(1));
        assert_eq!(vb::negotiate_version(0, 1), Some(1));
        assert_eq!(vb::negotiate_version(1, 7), Some(1));
        assert_eq!(vb::negotiate_version(0, u16::MAX), Some(1));
        // Disjoint / unknown windows: typed refusal, never silent.
        assert_eq!(vb::negotiate_version(2, 2), None);
        assert_eq!(vb::negotiate_version(2, u16::MAX), None);
        assert_eq!(vb::negotiate_version(0, 0), None);
        // Unknown feature bits are masked, never granted.
        assert_eq!(vb::negotiate_features(u32::MAX), vb::VB_FEATURES_V1);
        let doc = read_anchor(DOC);
        for needle in [
            "VB_ERR_UNSUPPORTED_VERSION",
            "negotiate_version",
            "never a silent",
            "never silently absorbed",
        ] {
            assert!(doc.contains(needle), "doc missing version-negotiate text: {needle}");
        }
    }

    // ── Doc shape ───────────────────────────────────────────────────

    /// The doc records architect ratification (flipped from the lane's
    /// PROPOSED by the architect's own commit — the AD3 pattern) plus the
    /// DQ-VB dispositions, and carries the freeze / version claims
    /// P30-R8 names.
    #[test]
    fn doc_is_ratified_with_dq_dispositions() {
        let doc = read_anchor(DOC);
        let header_end = doc.find("## 1.").expect("§1 exists");
        let header = &doc[..header_end];
        assert!(
            header.contains("Status: **RATIFIED**"),
            "status header must be RATIFIED post-merge"
        );
        assert!(
            header.contains("DQ dispositions (architect)"),
            "header must record the DQ-VB dispositions"
        );
        for needle in [
            "frozen at R0.12",
            "DQ-LDD-1",
            "P30-R8",
            "versioned",
            "`vmm`-private protocol",
            "ARCH-DECISION-3",
        ] {
            assert!(doc.contains(needle), "doc missing {needle}");
        }
    }

    /// The transport binding is named as the plan requires: a reliable
    /// ordered stream abstraction with the AF_VSOCK-over-virtio-vsock
    /// binding and the roadmap R-31-1/R-31-2 anchors.
    #[test]
    fn doc_names_the_stream_binding() {
        let doc = read_anchor(DOC);
        for needle in [
            "AF_VSOCK",
            "virtio-vsock",
            "SOCK_STREAM",
            "reliable",
            "ordered",
            "VB_VSOCK_PORT",
            "VB_VSOCK_HOST_CID",
            "VB_VSOCK_GUEST_CID",
            "R-31-1",
            "R-31-2",
            "full-duplex",
        ] {
            assert!(doc.contains(needle), "doc missing binding text: {needle}");
        }
    }

    /// The op-set v1 doc surface and the consts file are bijective —
    /// every `VB_OP_*` the doc tables exists, and none exists untabled.
    /// The session ops the plan names (HELLO/version-negotiate,
    /// EXPORT/ATTACH, FUNC_REQ/FUNC_RESP with request-ids, ERR taxonomy,
    /// teardown/epoch close) all appear.
    #[test]
    fn doc_op_table_bijective_with_consts() {
        let doc = read_anchor(DOC);
        let contract = read_anchor(CONTRACT_RS);
        let doc_ops = tokens_prefixed(&doc, "VB_OP_");
        let rs_ops = tokens_prefixed(&contract, "VB_OP_");
        assert_eq!(doc_ops, rs_ops, "doc §5 op table vs vbridge_contract.rs diverge");
        for needle in [
            "VB_OP_HELLO",
            "VB_OP_HELLO_ACK",
            "VB_OP_EXPORT",
            "VB_OP_EXPORT_ACK",
            "VB_OP_ATTACH",
            "VB_OP_ATTACH_ACK",
            "VB_OP_DETACH",
            "VB_OP_BYE",
            "VB_OP_ERR",
            "VB_OP_FUNC_REQ",
            "VB_OP_FUNC_RESP",
            "request-id",
            "epoch",
            "teardown",
            "version negotiat",
        ] {
            assert!(doc.contains(needle), "doc missing op-set text: {needle}");
        }
        // Direction discipline is documented for every op.
        assert!(doc.contains("C→A") && doc.contains("A→C"));
    }

    /// EN-03 hostility lands in both directions (R-LDD-4): typed errors,
    /// no silent success, no raw pointers, bounded fields — and the
    /// symmetric-validation clause (vmm validates the guest; vbridge
    /// validates the vmm identically).
    #[test]
    fn doc_carries_en03_both_directions() {
        let doc = read_anchor(DOC);
        for needle in [
            "EN-03",
            "R-LDD-4",
            "both directions",
            "hostile",
            "typed",
            "no silent success",
            "no raw pointers",
            "VB_MAX_PAYLOAD",
            "VB_NAME_MAX",
            "VB_ERR_DETAIL_MAX",
            "VB_MAX_INFLIGHT",
            "panic",
        ] {
            assert!(doc.contains(needle), "doc missing EN-03 text: {needle}");
        }
    }

    /// The open design sub-questions stand for the architect — the lane
    /// flags them rather than silently deciding.
    #[test]
    fn doc_dq_rows_stand_open() {
        let doc = read_anchor(DOC);
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("DQ-VB-{n}")),
                "doc §9 missing DQ-VB-{n}"
            );
        }
        assert!(doc.contains("architect"), "DQ table must name the architect");
    }
}
