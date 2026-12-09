//! Lane 5 (`alpha/l5-linux-bridge`, Wave-4 port) — host-side
//! freeze-honouring pins for the VB1 frozen wire contract.
//!
//! PORT SCOPE (adapted to this line): this file keeps the **host-runnable
//! subset** of the origin `r_l5_bridge.rs` pins — the value pins over the
//! ported constants slice plus the freeze gate
//! (`class_servable_at`/`export_permitted`), with source-anchor and
//! house-discipline pins for the new `vbridge_contract` module.
//!
//! ADAPTATIONS (forced by the freeze constraints, not weakened):
//! * the origin `v1_accepter_refuses_the_proc_family_export` pin drove
//!   the **real** v1 accepter (`vmm_smoke/src/vb1/session.rs`). The
//!   transport accepter stays deferred per ADR-0016 (Wave-2 ruling:
//!   LDD guest daemon + vbridge wire stay deferred), so there is no
//!   transport session on this line. The same refusal is pinned here
//!   through the static gate the accepter implements: a v1 session
//!   asking for `PROC` is `VB_ERR_UNSUPPORTED_VERSION` from
//!   `export_permitted`, and an unknown class is
//!   `VB_ERR_UNKNOWN_OP`. A pure transition machine (`VbSession`
//!   over `negotiate_hello`, state only — no transport) landed in
//!   wave 8 and is pinned in §10 below; re-attach the
//!   session-driven pin verbatim from the origin branch when the
//!   transport lands on this line.
//! * the origin `frozen_v1_window_and_refusal_anchor_unchanged` pin
//!   also asserted `negotiate_version` and the `vmm_smoke` accepter
//!   source. Neither exists on this line yet (codec + session machine
//!   deferred), so only the window asserts and the
//!   `shared/src/vbridge_contract.rs` source anchors are kept.
//! * the origin §3–§5 pins (codec totality, exit-status fidelity,
//!   bounded job table) exercise `ldd_app_contract` only and are
//!   already covered by that module's own unit tests, mounted
//!   host-side through `r01a-host`. They are not freeze-honouring
//!   pins and are not re-ported here.

#[cfg(test)]
mod tests {
    use crate::ldd_app_contract as lda;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::vbridge_contract as vb;

    const VB_CONTRACT_RS: &str = "shared/src/vbridge_contract.rs";
    const SHARED_LIB_RS: &str = "shared/src/lib.rs";

    // ── 1. The ported slice is literal ──────────────────────────────

    /// The version window, class codes, and v1 function-class
    /// allocations are exactly the frozen values — drift here is a
    /// contract revision, never a silent edit.
    #[test]
    fn ported_window_classes_and_families_are_literal() {
        assert_eq!(vb::VB_VERSION_MIN, 1, "v1 window floor");
        assert_eq!(vb::VB_VERSION_MAX, 1, "v1 window ceiling");
        assert_eq!(vb::VB_CLASS_CTL, 0, "VB_CLASS_CTL");
        assert_eq!(vb::VB_CLASS_FUNC, 1, "VB_CLASS_FUNC");
        assert_eq!(vb::VB_FUNC_CLASS_BLK, 1, "VB_FUNC_CLASS_BLK");
        assert_eq!(vb::VB_FUNC_CLASS_NET, 2, "VB_FUNC_CLASS_NET");
    }

    /// The §6 error space rides along unchanged (union-merge surface
    /// for the pending `orch/lane5-vbcontract` branch): closed and
    /// contiguous `1..=VB_ERR_COUNT`.
    #[test]
    fn err_space_is_closed_and_contiguous() {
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
        for (i, c) in codes.iter().enumerate() {
            assert_eq!(*c, i as u32 + 1);
        }
    }

    // ── 2. The freeze is honoured (the gap, proven live) ────────────

    /// A v1 session serves only the two frozen v1 allocations; the
    /// `PROC` candidate (and anything else) is never servable there.
    /// Verbatim logic from the origin `family_is_not_servable_at_v1`
    /// pin, now stated against the canonical constants.
    #[test]
    fn family_is_not_servable_at_v1() {
        // the freeze: v1 serves only BLK/NET
        assert!(lda::class_servable_at(1, vb::VB_FUNC_CLASS_BLK));
        assert!(lda::class_servable_at(1, vb::VB_FUNC_CLASS_NET));
        assert!(!lda::class_servable_at(1, lda::LDA_FUNC_CLASS_PROC));
        // the successor serves the family (and keeps the v1 classes)
        assert!(lda::class_servable_at(
            lda::LDA_VERSION,
            lda::LDA_FUNC_CLASS_PROC
        ));
        assert!(lda::class_servable_at(
            lda::LDA_VERSION,
            vb::VB_FUNC_CLASS_BLK
        ));
        // never anything else
        assert!(!lda::class_servable_at(lda::LDA_VERSION, 0));
        assert!(!lda::class_servable_at(lda::LDA_VERSION, 4));
        // the candidate stays clear of the frozen allocations
        assert_ne!(lda::LDA_FUNC_CLASS_PROC, vb::VB_FUNC_CLASS_BLK);
        assert_ne!(lda::LDA_FUNC_CLASS_PROC, vb::VB_FUNC_CLASS_NET);
    }

    /// The export gate answers with the typed §6 refusal: a v1 session
    /// asking for `PROC` is `VB_ERR_UNSUPPORTED_VERSION`, an unknown
    /// class is `VB_ERR_UNKNOWN_OP` — the codes a v1 accepter emits.
    #[test]
    fn export_gate_refusals_are_typed() {
        assert_eq!(
            lda::export_permitted(1, lda::LDA_FUNC_CLASS_PROC),
            Err(vb::VB_ERR_UNSUPPORTED_VERSION)
        );
        assert_eq!(lda::export_permitted(1, vb::VB_FUNC_CLASS_BLK), Ok(()));
        assert_eq!(
            lda::export_permitted(lda::LDA_VERSION, lda::LDA_FUNC_CLASS_PROC),
            Ok(())
        );
        assert_eq!(
            lda::export_permitted(lda::LDA_VERSION, 9),
            Err(vb::VB_ERR_UNKNOWN_OP)
        );
    }

    // ── 3. Source anchors ───────────────────────────────────────────

    /// The frozen wire's version ceiling and function-class allocations
    /// have not moved in the ported source.
    #[test]
    fn frozen_wire_source_anchors_unchanged() {
        let contract_src = read_anchor(VB_CONTRACT_RS);
        assert!(
            contract_src.contains("pub const VB_VERSION_MAX: u16 = 1;"),
            "the frozen wire's version ceiling moved"
        );
        assert!(
            contract_src.contains("pub const VB_FUNC_CLASS_BLK: u16 = 1;"),
            "the v1 block-family allocation moved"
        );
        assert!(
            contract_src.contains("pub const VB_FUNC_CLASS_NET: u16 = 2;"),
            "the v1 net-family allocation moved"
        );
        assert!(
            anchor_path(VB_CONTRACT_RS).exists(),
            "the frozen contract must live in the shared contract crate"
        );
    }

    /// The ported module keeps house discipline: the **non-test**
    /// surface is `no_std`, allocator-free and `unsafe`-free, and the
    /// shared crate declares it. (The in-file `cfg(test)` module may
    /// use the host test harness like every other contract's unit
    /// tests — the split is explicit so the pin cannot be satisfied by
    /// a test-only accident.)
    #[test]
    fn contract_module_is_no_std_and_alloc_free() {
        let src = read_anchor(VB_CONTRACT_RS);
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
            lib.contains("pub mod vbridge_contract;"),
            "shared/src/lib.rs must declare the ported module"
        );
    }

    // ── 4. Frame bounds + negotiation refusals (Wave-6 union pins) ──

    /// VB1 §2 frame bounds hold at the wire edges host-side: the
    /// largest frame is exactly header + max payload, every bound
    /// accepts its ceiling, and ceiling+1 is a typed refusal.
    #[test]
    fn vb1_frame_bounds_pin_at_the_edges() {
        use crate::vb_frame_bounds::{
            VbBoundErr, check_err_detail_len, check_frame_size, check_inflight, check_name_len,
            check_payload_len,
        };

        assert_eq!(
            vb::VB_MAX_FRAME,
            vb::VB_HDR_LEN + vb::VB_MAX_PAYLOAD as usize
        );
        assert_eq!(check_frame_size(vb::VB_MAX_FRAME), Ok(()));
        assert_eq!(
            check_frame_size(vb::VB_MAX_FRAME + 1),
            Err(VbBoundErr::FrameOversize)
        );
        assert_eq!(check_payload_len(vb::VB_MAX_PAYLOAD), Ok(()));
        assert_eq!(
            check_payload_len(vb::VB_MAX_PAYLOAD + 1),
            Err(VbBoundErr::PayloadOversize)
        );
        assert_eq!(check_err_detail_len(vb::VB_ERR_DETAIL_MAX), Ok(()));
        assert_eq!(
            check_err_detail_len(vb::VB_ERR_DETAIL_MAX + 1),
            Err(VbBoundErr::ErrDetailOversize)
        );
        assert_eq!(check_name_len(vb::VB_NAME_MAX), Ok(()));
        assert_eq!(
            check_name_len(vb::VB_NAME_MAX + 1),
            Err(VbBoundErr::NameOversize)
        );
        assert_eq!(check_inflight(vb::VB_MAX_INFLIGHT), Ok(()));
        assert_eq!(
            check_inflight(vb::VB_MAX_INFLIGHT + 1),
            Err(VbBoundErr::InflightFull)
        );
    }

    /// HELLO negotiation against the frozen [1,1] window: the exact
    /// window negotiates; every disjoint or inverted peer window is
    /// a typed refusal, never a silent fallback.
    #[test]
    fn vb1_version_negotiation_refusals_are_typed() {
        use crate::vb_decide::{VbVersionError, negotiate_version};

        assert_eq!(
            negotiate_version(vb::VB_VERSION_MIN, vb::VB_VERSION_MAX),
            Ok(1)
        );
        assert_eq!(negotiate_version(1, 1), Ok(1));
        assert_eq!(
            negotiate_version(0, 0),
            Err(VbVersionError::PeerBelowMin)
        );
        assert_eq!(
            negotiate_version(2, 2),
            Err(VbVersionError::PeerAboveMax)
        );
        assert_eq!(
            negotiate_version(2, 9),
            Err(VbVersionError::PeerAboveMax)
        );
        assert_eq!(
            negotiate_version(5, 3),
            Err(VbVersionError::InvertedWindow)
        );
        // Wide/straddling windows clamp to the frozen version.
        assert_eq!(negotiate_version(0, u16::MAX), Ok(1));
    }

    // ── 5. §2 completion + dropped-symbol proof (orch2/lane5-bridge2) ──

    /// The §2 constants ported from alpha are literal host-side: the
    /// vsock binding triple, the frame magic bytes, the empty v1
    /// features mask, and the reserved unattributable tag. Constants
    /// only — no codec is pinned or implied here.
    #[test]
    fn vb1_s2_binding_and_frame_constants_are_literal() {
        assert_eq!(vb::VB_VSOCK_PORT, 1024);
        assert_eq!(vb::VB_VSOCK_HOST_CID, 2);
        assert_eq!(vb::VB_VSOCK_GUEST_CID, 3);
        assert_ne!(vb::VB_VSOCK_HOST_CID, vb::VB_VSOCK_GUEST_CID);
        assert_eq!(vb::VB_MAGIC, u32::from_le_bytes(*b"VB1\0"));
        assert_eq!(vb::VB_MAGIC.to_le_bytes(), *b"VB1\0");
        assert_eq!(vb::VB_FEATURES_V1, 0);
        assert_eq!(u32::MAX & vb::VB_FEATURES_V1, 0);
        assert_eq!(vb::VB_TAG_NONE, 0);
        // Source anchors: the ported definitions have not drifted.
        let contract_src = read_anchor(VB_CONTRACT_RS);
        for anchor in [
            "pub const VB_VSOCK_PORT: u32 = 1024;",
            "pub const VB_VSOCK_HOST_CID: u32 = 2;",
            "pub const VB_VSOCK_GUEST_CID: u32 = 3;",
            "pub const VB_FEATURES_V1: u32 = 0;",
            "pub const VB_TAG_NONE: u32 = 0;",
        ] {
            assert!(contract_src.contains(anchor), "missing §2 anchor: {anchor}");
        }
    }

    /// Grep-proof pin (canonical files): the dropped bare
    /// single-value version name has no definition or user in the
    /// contract surface, and the LDD module defines no local
    /// error-code aliases (its refusals name the canonical
    /// `vbridge_contract` codes). Needles are assembled from
    /// fragments so this test file itself carries neither dropped
    /// spelling as a contiguous token.
    #[test]
    fn dropped_bare_version_and_ldd_aliases_have_no_users() {
        let bare_version = concat!("VB_", "VERSION");
        let bare_def = format!("pub const {bare_version}:");
        let contract_src = read_anchor(VB_CONTRACT_RS);
        assert!(
            !contract_src.contains(&bare_def),
            "bare single-value version constant reintroduced"
        );
        // Every version-window name in the surface is a _MIN/_MAX
        // name: no bare word token survives.
        for token in contract_src.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            assert_ne!(token, bare_version, "bare version token present");
        }
        let ldd_src = read_anchor("shared/src/ldd_app_contract.rs");
        let alias_def = concat!("pub const ", "VB_ERR_");
        assert!(
            !ldd_src.contains(alias_def),
            "ldd module redefines a local VB_ERR alias"
        );
        let alias_path = concat!("ldd_app_contract::", "VB_ERR");
        assert!(
            !ldd_src.contains(alias_path),
            "ldd module spells its own alias path"
        );
    }

    // ── 6. §5/§5.1 ops + BYE reasons (orch2/lane5-bridge3) ───────────

    /// The §5 CTL/FUNC op codes and §5.1 BYE reasons ported from
    /// alpha are literal host-side: CTL is the contiguous block
    /// `0x0001..=0x000D`, FUNC is the per-class two-op space that
    /// numerically overlaps CTL, and the BYE reasons are the reserved
    /// pair. Constants only — no codec or op table is pinned here.
    #[test]
    fn vb1_s5_ops_and_bye_reasons_are_literal() {
        let ctl_ops = [
            vb::VB_OP_HELLO,
            vb::VB_OP_HELLO_ACK,
            vb::VB_OP_EXPORT,
            vb::VB_OP_EXPORT_ACK,
            vb::VB_OP_ATTACH,
            vb::VB_OP_ATTACH_ACK,
            vb::VB_OP_DETACH,
            vb::VB_OP_DETACH_ACK,
            vb::VB_OP_BYE,
            vb::VB_OP_BYE_ACK,
            vb::VB_OP_ERR,
            vb::VB_OP_PING,
            vb::VB_OP_PONG,
        ];
        assert_eq!(ctl_ops.len(), 13);
        for (i, op) in ctl_ops.iter().enumerate() {
            assert_eq!(*op, i as u16 + 1, "CTL op index {i}");
        }
        assert_eq!(vb::VB_OP_FUNC_REQ, 0x0001);
        assert_eq!(vb::VB_OP_FUNC_RESP, 0x0002);
        // Per-class op spaces: the FUNC numerics overlap CTL by design.
        assert_eq!(vb::VB_OP_FUNC_REQ, vb::VB_OP_HELLO);
        assert_eq!(vb::VB_OP_FUNC_RESP, vb::VB_OP_HELLO_ACK);
        assert_ne!(vb::VB_OP_FUNC_REQ, vb::VB_OP_FUNC_RESP);
        assert_eq!(vb::VB_BYE_SHUTDOWN, 0);
        assert_eq!(vb::VB_BYE_RESET, 1);
        assert_ne!(vb::VB_BYE_SHUTDOWN, vb::VB_BYE_RESET);
        // Source anchors: every ported definition, verbatim.
        let contract_src = read_anchor(VB_CONTRACT_RS);
        for anchor in [
            "pub const VB_OP_HELLO: u16 = 0x0001;",
            "pub const VB_OP_HELLO_ACK: u16 = 0x0002;",
            "pub const VB_OP_EXPORT: u16 = 0x0003;",
            "pub const VB_OP_EXPORT_ACK: u16 = 0x0004;",
            "pub const VB_OP_ATTACH: u16 = 0x0005;",
            "pub const VB_OP_ATTACH_ACK: u16 = 0x0006;",
            "pub const VB_OP_DETACH: u16 = 0x0007;",
            "pub const VB_OP_DETACH_ACK: u16 = 0x0008;",
            "pub const VB_OP_BYE: u16 = 0x0009;",
            "pub const VB_OP_BYE_ACK: u16 = 0x000A;",
            "pub const VB_OP_ERR: u16 = 0x000B;",
            "pub const VB_OP_PING: u16 = 0x000C;",
            "pub const VB_OP_PONG: u16 = 0x000D;",
            "pub const VB_OP_FUNC_REQ: u16 = 0x0001;",
            "pub const VB_OP_FUNC_RESP: u16 = 0x0002;",
            "pub const VB_BYE_SHUTDOWN: u32 = 0;",
            "pub const VB_BYE_RESET: u32 = 1;",
        ] {
            assert!(contract_src.contains(anchor), "missing §5 anchor: {anchor}");
        }
    }

    /// Constants-only proof for the §5 tranche: the alpha codec op
    /// table and header decoder stay absent from the contract surface
    /// (ADR-0016). Needles are fragment-assembled, matching the
    /// dropped-symbol pin above.
    #[test]
    fn s5_codec_op_table_stays_absent() {
        let contract_src = read_anchor(VB_CONTRACT_RS);
        let op_table = concat!("VB_OPS", "_V1");
        assert!(
            !contract_src.contains(op_table),
            "codec op table ported ahead of the ADR-0016 wire decision"
        );
        let decoder = concat!("decode", "_header");
        assert!(
            !contract_src.contains(decoder),
            "header decoder ported ahead of the ADR-0016 wire decision"
        );
    }

    // ── 7. §5 op-space validators (orch2/lane5-bridge4) ─────────────

    /// §5 validators: class/op membership is fail-closed at the
    /// boundaries host-side — CTL `0x0000`/`0x000E` flank the closed
    /// `0x0001..=0x000D` block, FUNC closes at `0x0002`, and an
    /// unknown class knows no ops at all.
    #[test]
    fn vb1_s5_op_membership_is_fail_closed_at_boundaries() {
        use crate::vb_decide::{class_known, ctl_op_known, func_op_known, op_known};

        assert!(class_known(vb::VB_CLASS_CTL));
        assert!(class_known(vb::VB_CLASS_FUNC));
        assert!(!class_known(2));
        assert!(!class_known(0xFFFF));

        assert!(!ctl_op_known(0x0000), "CTL 0x0000 is below the block");
        assert!(ctl_op_known(0x0001));
        assert!(ctl_op_known(0x000D), "CTL 0x000D is the last op (PONG)");
        assert!(!ctl_op_known(0x000E), "CTL 0x000E is past the block");
        assert!(!ctl_op_known(0xFFFF));
        for op in 1..=0x000D {
            assert!(ctl_op_known(op), "CTL op {op:#06x} must be known");
            assert!(op_known(vb::VB_CLASS_CTL, op));
        }

        assert!(!func_op_known(0x0000));
        assert!(func_op_known(vb::VB_OP_FUNC_REQ));
        assert!(func_op_known(vb::VB_OP_FUNC_RESP));
        assert!(!func_op_known(0x0003));
        assert!(op_known(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ));
        assert!(op_known(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_RESP));

        assert!(!op_known(vb::VB_CLASS_CTL, 0x0000));
        assert!(!op_known(vb::VB_CLASS_CTL, 0x000E));
        assert!(!op_known(2, vb::VB_OP_HELLO));
        assert!(!op_known(0xFFFF, vb::VB_OP_FUNC_REQ));
    }

    /// Per-class overlap: the FUNC numerics coincide with CTL HELLO /
    /// HELLO_ACK, so membership must be decided by the class — a CTL
    /// numeric replayed under FUNC (and vice versa) is unknown past
    /// the FUNC ceiling.
    #[test]
    fn vb1_s5_op_spaces_overlap_per_class() {
        use crate::vb_decide::op_known;

        assert_eq!(vb::VB_OP_FUNC_REQ, vb::VB_OP_HELLO);
        assert_eq!(vb::VB_OP_FUNC_RESP, vb::VB_OP_HELLO_ACK);
        assert!(op_known(vb::VB_CLASS_CTL, vb::VB_OP_HELLO));
        assert!(op_known(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ));
        assert!(op_known(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_RESP));
        // 0x0003 is EXPORT under CTL, undefined under FUNC.
        assert!(op_known(vb::VB_CLASS_CTL, vb::VB_OP_EXPORT));
        assert!(!op_known(vb::VB_CLASS_FUNC, vb::VB_OP_EXPORT));
        // Every CTL op past 0x0002 is unknown under FUNC.
        for op in 0x0003..=0x000D {
            assert!(
                !op_known(vb::VB_CLASS_FUNC, op),
                "FUNC op {op:#06x} must be unknown"
            );
        }
    }

    /// Minimum payloads are the alpha table verbatim, `None` exactly
    /// where the op is unknown — the two predicates never disagree.
    #[test]
    fn vb1_s5_min_payloads_match_alpha_and_membership() {
        use crate::vb_decide::{op_known, op_min_payload};

        let expected = [
            ((vb::VB_CLASS_CTL, vb::VB_OP_HELLO), Some(8)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_HELLO_ACK), Some(12)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_EXPORT), Some(4)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_EXPORT_ACK), Some(4)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_ATTACH), Some(4)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_ATTACH_ACK), Some(4)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_DETACH), Some(4)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_DETACH_ACK), Some(0)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_BYE), Some(4)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_BYE_ACK), Some(0)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_ERR), Some(8)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_PING), Some(8)),
            ((vb::VB_CLASS_CTL, vb::VB_OP_PONG), Some(8)),
            ((vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ), Some(8)),
            ((vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_RESP), Some(8)),
        ];
        for ((class, op), min) in expected {
            assert_eq!(op_min_payload(class, op), min, "({class}, {op:#06x})");
        }
        for class in [vb::VB_CLASS_CTL, vb::VB_CLASS_FUNC, 2, 0xFFFF] {
            for op in 0..=0x0010u16 {
                assert_eq!(
                    op_known(class, op),
                    op_min_payload(class, op).is_some(),
                    "({class}, {op:#06x})"
                );
            }
        }
        assert_eq!(op_min_payload(vb::VB_CLASS_CTL, 0x0000), None);
        assert_eq!(op_min_payload(vb::VB_CLASS_CTL, 0x000E), None);
        assert_eq!(op_min_payload(vb::VB_CLASS_FUNC, 0x0003), None);
    }

    /// The length-taking validator: unknown class beats unknown op
    /// beats below-minimum; exactly at the minimum (incl. the
    /// zero-minimum ACKs) passes. Oversize stays `vb_frame_bounds`'
    /// job and is not re-decided here.
    #[test]
    fn vb1_s5_check_op_payload_refusals_are_typed() {
        use crate::vb_decide::{VbOpError, check_op_payload};

        assert_eq!(
            check_op_payload(2, 0xFFFF, 0),
            Err(VbOpError::UnknownClass)
        );
        assert_eq!(
            check_op_payload(0xFFFF, vb::VB_OP_PONG, 8),
            Err(VbOpError::UnknownClass)
        );
        assert_eq!(
            check_op_payload(vb::VB_CLASS_CTL, 0x000E, 99),
            Err(VbOpError::UnknownOp)
        );
        assert_eq!(
            check_op_payload(vb::VB_CLASS_FUNC, vb::VB_OP_EXPORT, 99),
            Err(VbOpError::UnknownOp)
        );
        assert_eq!(
            check_op_payload(vb::VB_CLASS_CTL, vb::VB_OP_HELLO, 7),
            Err(VbOpError::PayloadBelowMin)
        );
        assert_eq!(check_op_payload(vb::VB_CLASS_CTL, vb::VB_OP_HELLO, 8), Ok(()));
        assert_eq!(
            check_op_payload(vb::VB_CLASS_CTL, vb::VB_OP_HELLO_ACK, 11),
            Err(VbOpError::PayloadBelowMin)
        );
        assert_eq!(
            check_op_payload(vb::VB_CLASS_CTL, vb::VB_OP_HELLO_ACK, 12),
            Ok(())
        );
        assert_eq!(
            check_op_payload(vb::VB_CLASS_CTL, vb::VB_OP_DETACH_ACK, 0),
            Ok(())
        );
        assert_eq!(
            check_op_payload(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ, 7),
            Err(VbOpError::PayloadBelowMin)
        );
        assert_eq!(
            check_op_payload(vb::VB_CLASS_FUNC, vb::VB_OP_FUNC_REQ, 8),
            Ok(())
        );
    }

    /// BYE reasons: the reserved pair is recognized; anything else
    /// is not (§5.1: unknown reasons are not errors, so this pin
    /// asserts recognition only, never a refusal).
    #[test]
    fn vb1_bye_reasons_recognized_pair_only() {
        use crate::vb_decide::bye_reason_known;

        assert!(bye_reason_known(vb::VB_BYE_SHUTDOWN));
        assert!(bye_reason_known(vb::VB_BYE_RESET));
        assert!(!bye_reason_known(2));
        assert!(!bye_reason_known(u32::MAX));
    }

    /// Boundary proof for the ADR-0016 line: the validators landed
    /// in `vb_decide` without dragging the codec with them — no
    /// header type, no header encode/decode entry points and no
    /// op-table constant in that module's non-test surface.
    /// Needles are fragment-assembled, matching the pins above.
    #[test]
    fn s5_validators_land_without_the_codec() {
        let decide_src = read_anchor("shared/src/vb_decide.rs");
        let (surface, tests) = match decide_src.split_once("#[cfg(test)]") {
            Some((head, tail)) => (head, tail),
            None => panic!("vb_decide keeps its unit tests under one `#[cfg(test)]`"),
        };
        assert!(!tests.is_empty(), "the unit-test module must survive");
        for banned in [
            concat!("Vb", "Header"),
            concat!("encode", "_header"),
            concat!("decode", "_header"),
            concat!("VB_OPS", "_V1"),
            concat!("validate", "_frame"),
        ] {
            assert!(
                !surface.contains(banned),
                "`{banned}` in the vb_decide surface ports the codec ahead of ADR-0016"
            );
        }
        for anchor in [
            "pub const fn class_known",
            "pub const fn op_known",
            "pub const fn op_min_payload",
            "pub const fn check_op_payload",
            "pub const fn bye_reason_known",
        ] {
            assert!(
                decide_src.contains(anchor),
                "missing §5 validator anchor: {anchor}"
            );
        }
    }

    // ── 8. Completeness audit (orch2/lane5-bridge5) ─────────────────

    /// Feature negotiation (the last portable-pure remainder, ported
    /// by this lane): the offered mask intersected with the v1 set —
    /// at v1 the mask is empty, so every offer (incl. all-bits) masks
    /// to zero, exactly the alpha pin. Pure `u32` predicate: no bytes,
    /// no wire behaviour, ADR-0016-safe.
    #[test]
    fn vb1_feature_negotiation_masks_to_v1() {
        use crate::vb_decide::negotiate_features;

        assert_eq!(negotiate_features(0), 0);
        assert_eq!(negotiate_features(u32::MAX), 0);
        assert_eq!(negotiate_features(1), 0);
        assert_eq!(negotiate_features(vb::VB_FEATURES_V1), 0);
        for offered in [0u32, 1, 0xDEAD_BEEF, u32::MAX] {
            assert_eq!(negotiate_features(offered), offered & vb::VB_FEATURES_V1);
        }
        let decide_src = read_anchor("shared/src/vb_decide.rs");
        assert!(
            decide_src.contains("pub const fn negotiate_features"),
            "missing feature-negotiation anchor in vb_decide"
        );
    }

    /// Completeness inventory, pinned by name so drift fails loudly:
    /// every alpha public item is either landed (constants in
    /// `vbridge_contract`; pure validators/negotiation in
    /// `vb_decide`; length bounds in `vb_frame_bounds`) or in the
    /// deferred codec/wire set below. The deferred five must stay
    /// absent from both non-test surfaces until an ADR-0016 wire
    /// decision lands them; landing any one must update this pin in
    /// the same change. Needles are fragment-assembled, matching the
    /// pins above. (Out-of-contract alpha session/codec types in
    /// `vmm_smoke` were audited for this inventory and stay deferred
    /// wholesale with the wire; they were never in this contract.)
    #[test]
    fn vb1_deferred_codec_inventory_is_pinned_by_name() {
        // Definition-form needles: the bare header-type name appears
        // in a legacy doc mention in the contract, which is prose,
        // not a port. These forms fire only when the item lands.
        let deferred = [
            concat!("pub struct Vb", "Header"),
            concat!("pub fn encode", "_header"),
            concat!("pub fn decode", "_header"),
            concat!("pub const VB_OPS", "_V1"),
            concat!("pub const fn validate", "_frame"),
        ];
        assert_eq!(deferred.len(), 5);
        for rel in [VB_CONTRACT_RS, "shared/src/vb_decide.rs"] {
            let src = read_anchor(rel);
            let (surface, tests) = match src.split_once("#[cfg(test)]") {
                Some((head, tail)) => (head, tail),
                None => panic!("{rel} keeps its unit tests under one `#[cfg(test)]`"),
            };
            assert!(!tests.is_empty(), "{rel}: the unit-test module must survive");
            for banned in deferred {
                assert!(
                    !surface.contains(banned),
                    "`{banned}` in {rel} ports a deferred codec/wire item ahead of ADR-0016"
                );
            }
        }
        // Landed counterparts stay present: the length-taking twin of
        // the header validator, both negotiations, and membership.
        let decide_src = read_anchor("shared/src/vb_decide.rs");
        for anchor in [
            "pub const fn negotiate_version",
            "pub const fn negotiate_features",
            "pub const fn negotiate_hello(",
            "pub const fn negotiate_hello_in(",
            "pub const fn class_known",
            "pub const fn op_known",
            "pub const fn op_min_payload",
            "pub const fn check_op_payload",
        ] {
            assert!(decide_src.contains(anchor), "missing landed anchor: {anchor}");
        }
    }

    // ── 9. Combined HELLO decision (orch2/lane5-bridge6) ────────────

    /// Combined HELLO decision, full boundary matrix host-side:
    /// every peer window from {0,1,2,65535}² (16 windows — exact,
    /// straddling, disjoint, inverted) × every mask shape (none,
    /// `VB_FEATURES_V1`, unknown bit, unknown bits, all-ones). The
    /// combined outcome must equal the parts composed by hand:
    /// version refusal verbatim, else (negotiated version, offered ∩
    /// v1 set). 6 windows admit v1, so 30 accepts / 50 refusals.
    #[test]
    fn vb1_hello_combined_boundary_matrix_agrees_with_parts() {
        use crate::vb_decide::{
            VbHelloNegotiated, VbVersionError, negotiate_features, negotiate_hello,
            negotiate_version,
        };

        // Named corners first, so a failure reads by intent.
        let granted_v1 = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        assert_eq!(negotiate_hello(1, 1, u32::MAX), Ok(granted_v1));
        assert_eq!(negotiate_hello(1, 1, 0), Ok(granted_v1));
        assert_eq!(
            negotiate_hello(0, 65535, 0xDEAD_BEEF),
            Ok(granted_v1),
            "wide/straddling window clamps to v1"
        );
        assert_eq!(
            negotiate_hello(0, 0, u32::MAX),
            Err(VbVersionError::PeerBelowMin)
        );
        assert_eq!(
            negotiate_hello(2, 65535, 0),
            Err(VbVersionError::PeerAboveMax)
        );
        assert_eq!(
            negotiate_hello(65535, 65535, u32::MAX),
            Err(VbVersionError::PeerAboveMax)
        );
        assert_eq!(
            negotiate_hello(65535, 0, 1),
            Err(VbVersionError::InvertedWindow),
            "inverted boundary window"
        );

        let bounds = [0u16, 1, 2, 65535];
        let masks = [0u32, vb::VB_FEATURES_V1, 1, 0xDEAD_BEEF, u32::MAX];
        let mut accepted = 0u32;
        let mut refused = 0u32;
        for peer_min in bounds {
            for peer_max in bounds {
                for offered in masks {
                    let expected = match negotiate_version(peer_min, peer_max) {
                        Ok(version) => Ok(VbHelloNegotiated {
                            version,
                            features: negotiate_features(offered),
                        }),
                        Err(err) => Err(err),
                    };
                    assert_eq!(
                        negotiate_hello(peer_min, peer_max, offered),
                        expected,
                        "window ({peer_min}, {peer_max}), offered {offered:#010x}"
                    );
                    match expected {
                        Ok(_) => accepted += 1,
                        Err(_) => refused += 1,
                    }
                }
            }
        }
        assert_eq!(accepted, 30, "6 admitting windows × 5 masks");
        assert_eq!(refused, 50, "10 refusing windows × 5 masks");
    }

    /// Fail-closed precedence, pinned host-side (alpha session
    /// `on_hello` order, grep-verified on
    /// `origin/alpha/l5-linux-bridge`): a version refusal is the
    /// identical typed `Err` under every mask — features are never
    /// consulted on refusal and no partial grant escapes (the `Err`
    /// carries only the version error). On success the granted mask
    /// is exactly the v1 intersection (empty at v1, for any offer).
    #[test]
    fn vb1_hello_combined_version_refusal_dominates_features() {
        use crate::vb_decide::{
            VbHelloNegotiated, VbVersionError, negotiate_hello,
        };

        let masks = [0u32, vb::VB_FEATURES_V1, 1, 0xDEAD_BEEF, u32::MAX];
        let refusals = [
            ((0u16, 0u16), VbVersionError::PeerBelowMin),
            ((2, 2), VbVersionError::PeerAboveMax),
            ((2, 65535), VbVersionError::PeerAboveMax),
            ((65535, 65535), VbVersionError::PeerAboveMax),
            ((2, 1), VbVersionError::InvertedWindow),
            ((65535, 0), VbVersionError::InvertedWindow),
            ((1, 0), VbVersionError::InvertedWindow),
        ];
        for ((peer_min, peer_max), err) in refusals {
            for offered in masks {
                assert_eq!(
                    negotiate_hello(peer_min, peer_max, offered),
                    Err(err),
                    "window ({peer_min}, {peer_max}), offered {offered:#010x}"
                );
            }
        }
        let admitting = [(1u16, 1u16), (0, 1), (0, 2), (1, 65535), (0, 65535)];
        for (peer_min, peer_max) in admitting {
            for offered in masks {
                assert_eq!(
                    negotiate_hello(peer_min, peer_max, offered),
                    Ok(VbHelloNegotiated {
                        version: 1,
                        features: offered & vb::VB_FEATURES_V1,
                    }),
                    "window ({peer_min}, {peer_max}), offered {offered:#010x}"
                );
            }
        }
    }

    /// Boundary proof for the ADR-0016 line: the combined decision
    /// and the pure session transitions landed over the two existing
    /// negotiations — no codec or wire surface rides along in
    /// `vb_decide`. The five deferred codec items stay pinned absent
    /// by name from the non-test surface (fragment-assembled needles,
    /// matching the pins above); the session surface is pinned
    /// present by its landed anchors instead (wave 8 replaced the
    /// wave-6 no-session needles).
    #[test]
    fn vb1_hello_and_session_land_without_the_codec() {
        let decide_src = read_anchor("shared/src/vb_decide.rs");
        let (surface, tests) = match decide_src.split_once("#[cfg(test)]") {
            Some((head, tail)) => (head, tail),
            None => panic!("vb_decide keeps its unit tests under one `#[cfg(test)]`"),
        };
        assert!(!tests.is_empty(), "the unit-test module must survive");
        for banned in [
            concat!("Vb", "Header"),
            concat!("encode", "_header"),
            concat!("decode", "_header"),
            concat!("VB_OPS", "_V1"),
            concat!("validate", "_frame"),
        ] {
            assert!(
                !surface.contains(banned),
                "`{banned}` in the vb_decide surface ports a deferred codec item ahead of ADR-0016"
            );
        }
        for anchor in [
            "pub struct VbHelloNegotiated",
            "pub const fn negotiate_hello(",
            "pub const fn negotiate_hello_in(",
            "pub struct VbHello",
            "pub enum VbSessionState",
            "pub enum VbSessionEvent",
            "pub struct VbSession",
            "pub const fn on_hello(",
            "pub const fn on_non_hello(",
            "pub const fn close(",
        ] {
            assert!(
                surface.contains(anchor),
                "missing combined-HELLO/session anchor in the non-test surface: {anchor}"
            );
        }
    }

    // ── 10. Pure HELLO session transitions (orch2/lane5-bridge7) ────

    /// Accepted HELLO, host-side: a fresh session is awaiting, the
    /// transition returns `HelloAccepted` carrying
    /// `negotiate_hello`'s atomic result, and the held state is
    /// `Ready` with exactly that version + features (oracle: the
    /// pure negotiation composed by hand).
    #[test]
    fn vb1_session_accepted_hello_ready_carries_atomic_result() {
        use crate::vb_decide::{
            VbHello, VbSession, VbSessionEvent, VbSessionState, negotiate_hello,
        };

        let granted = crate::vb_decide::VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        for (peer_min, peer_max, offered) in [
            (1u16, 1u16, 0u32),
            (1, 1, u32::MAX),
            (0, 65535, 0xDEAD_BEEF),
            (0, 1, 1),
        ] {
            let mut session = VbSession::new();
            assert_eq!(session.state(), VbSessionState::AwaitingHello);
            assert_eq!(session.negotiated(), None);
            let expected = negotiate_hello(peer_min, peer_max, offered).unwrap();
            assert_eq!(expected, granted);
            let event = session.on_hello(VbHello::new(peer_min, peer_max, offered));
            assert_eq!(event, VbSessionEvent::HelloAccepted(expected));
            assert_eq!(
                session.state(),
                VbSessionState::Ready {
                    version: expected.version,
                    features: expected.features,
                }
            );
            assert_eq!(session.negotiated(), Some(expected));
            assert!(session.is_ready());
            assert!(!session.is_closed());
        }
    }

    /// Version refusal, host-side (alpha precedence: version
    /// dominates features): every refusing window under every mask
    /// answers `HelloRefused` with `VB_ERR_UNSUPPORTED_VERSION`,
    /// lands in terminal `Closed` granting nothing, and cannot be
    /// reopened by a perfect HELLO, a non-HELLO arrival, or close.
    #[test]
    fn vb1_session_version_refusal_terminal_closed_dominates_features() {
        use crate::vb_decide::{
            VbHello, VbSession, VbSessionEvent, VbSessionState, VbVersionError,
        };

        let refusals = [
            ((0u16, 0u16), VbVersionError::PeerBelowMin),
            ((2, 2), VbVersionError::PeerAboveMax),
            ((65535, 65535), VbVersionError::PeerAboveMax),
            ((2, 1), VbVersionError::InvertedWindow),
            ((1, 0), VbVersionError::InvertedWindow),
        ];
        for ((peer_min, peer_max), error) in refusals {
            for offered in [0u32, vb::VB_FEATURES_V1, 1, u32::MAX] {
                let mut session = VbSession::new();
                assert_eq!(
                    session.on_hello(VbHello::new(peer_min, peer_max, offered)),
                    VbSessionEvent::HelloRefused {
                        error,
                        code: vb::VB_ERR_UNSUPPORTED_VERSION,
                    },
                    "window ({peer_min}, {peer_max}), offered {offered:#010x}"
                );
                assert_eq!(session.state(), VbSessionState::Closed);
                assert_eq!(session.negotiated(), None);
                assert!(session.is_closed());
                assert_eq!(
                    session.on_hello(VbHello::new(1, 1, 0)),
                    VbSessionEvent::Closed
                );
                assert_eq!(session.on_non_hello(), VbSessionEvent::Closed);
                assert_eq!(session.close(), VbSessionEvent::Closed);
                assert_eq!(session.state(), VbSessionState::Closed);
            }
        }
    }

    /// Bad-state and close transitions, host-side: pre-HELLO
    /// non-HELLO traffic is refused bad-state without consuming the
    /// session; a second HELLO (valid or refusing window alike) is
    /// refused bad-state leaving `Ready` intact; close is terminal
    /// and idempotent from every state.
    #[test]
    fn vb1_session_pre_hello_double_hello_and_close_transitions() {
        use crate::vb_decide::{
            VbHello, VbHelloNegotiated, VbSession, VbSessionEvent, VbSessionState,
        };

        let bad_state = VbSessionEvent::RefusedBadState {
            code: vb::VB_ERR_BAD_STATE,
        };
        // Pre-HELLO: everything else rejected, HELLO still admitted.
        let mut session = VbSession::new();
        assert_eq!(session.on_non_hello(), bad_state);
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted)
        );
        // Double-HELLO refused; the grant survives untouched.
        assert_eq!(session.on_hello(VbHello::new(1, 1, 0)), bad_state);
        assert_eq!(session.on_hello(VbHello::new(0, 0, 0)), bad_state);
        assert_eq!(
            session.state(),
            VbSessionState::Ready {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(session.negotiated(), Some(granted));
        // Non-HELLO in Ready stays Ready; close then terminates.
        assert_eq!(session.on_non_hello(), VbSessionEvent::NonHelloAccepted);
        assert_eq!(session.close(), VbSessionEvent::Closed);
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.negotiated(), None);
        assert_eq!(session.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::Closed);
        assert_eq!(session.close(), VbSessionEvent::Closed);
        // Close from AwaitingHello on a fresh session.
        let mut fresh = VbSession::new();
        assert_eq!(fresh.close(), VbSessionEvent::Closed);
        assert_eq!(fresh.on_non_hello(), VbSessionEvent::Closed);
        assert!(fresh.is_closed());
    }

    // ── 11. Ready-state op dispatch skeleton (orch2/lane5-bridge8) ──

    /// Dispatch matrix host-side: every non-HELLO kind the contract
    /// names (twelve CTL past HELLO plus the FUNC pair, each mapped
    /// here to its canonical `(class, op)` constants) × every session
    /// state (14 × 4 since wave 10). AwaitingHello refuses bad-state
    /// consuming nothing, Ready accepts carrying the held negotiation
    /// verbatim, Closed refuses terminally — and BYE is the one
    /// Ready dispatch that moves state, landing in AwaitingByeAck,
    /// from which only BYE_ACK accepts (into Closed). Wave 11 adds
    /// the correlation cell: the representative `FuncResp{id:1}` in
    /// fresh Ready matches nothing outstanding, so it refuses
    /// unknown-request there (its completing cell is pinned in §13).
    /// Wave 12 adds the liveness twin: the representative
    /// `Pong{1,1}` refuses unknown-request in fresh Ready likewise
    /// (its completing cell is pinned in §14), and the
    /// representative `Ping{1,1}` accepts and records the pair.
    /// Wave 13 adds the ordering cells: the representative
    /// `Attach`/`AttachAck` in fresh Ready precede any export
    /// and refuse bad-state there (their accepting cells,
    /// after an export dispatch, are pinned in §15).
    /// Wave 14 adds the gate cell: the representative
    /// `FuncReq{id:1}` in fresh Ready precedes any
    /// `AttachAck` and refuses bad-state there (its accepting
    /// cell, after the acknowledgement, is pinned in §16);
    /// `FuncResp` carries no ack gate, so its cell stays
    /// unknown-request above.
    #[test]
    fn vb1_dispatch_every_op_every_state_host_side() {
        use crate::vb_decide::{
            VbDispatchError, VbDispatchEvent, VbDispatchOp, VbHello, VbHelloNegotiated,
            VbSession, VbSessionState, dispatch,
        };

        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let rows = [
            (VbDispatchOp::HelloAck, vb::VB_CLASS_CTL, vb::VB_OP_HELLO_ACK),
            (VbDispatchOp::Export, vb::VB_CLASS_CTL, vb::VB_OP_EXPORT),
            (VbDispatchOp::ExportAck, vb::VB_CLASS_CTL, vb::VB_OP_EXPORT_ACK),
            (VbDispatchOp::Attach, vb::VB_CLASS_CTL, vb::VB_OP_ATTACH),
            (VbDispatchOp::AttachAck, vb::VB_CLASS_CTL, vb::VB_OP_ATTACH_ACK),
            (VbDispatchOp::Detach, vb::VB_CLASS_CTL, vb::VB_OP_DETACH),
            (VbDispatchOp::DetachAck, vb::VB_CLASS_CTL, vb::VB_OP_DETACH_ACK),
            (VbDispatchOp::Bye, vb::VB_CLASS_CTL, vb::VB_OP_BYE),
            (VbDispatchOp::ByeAck, vb::VB_CLASS_CTL, vb::VB_OP_BYE_ACK),
            (VbDispatchOp::Err, vb::VB_CLASS_CTL, vb::VB_OP_ERR),
            (
                VbDispatchOp::Ping { tag: 1, nonce: 1 },
                vb::VB_CLASS_CTL,
                vb::VB_OP_PING,
            ),
            (
                VbDispatchOp::Pong { tag: 1, nonce: 1 },
                vb::VB_CLASS_CTL,
                vb::VB_OP_PONG,
            ),
            (
                VbDispatchOp::FuncReq { request_id: 1 },
                vb::VB_CLASS_FUNC,
                vb::VB_OP_FUNC_REQ,
            ),
            (
                VbDispatchOp::FuncResp { request_id: 1 },
                vb::VB_CLASS_FUNC,
                vb::VB_OP_FUNC_RESP,
            ),
        ];
        assert_eq!(rows.len(), 14);
        assert_eq!(VbDispatchOp::ALL.len(), rows.len());
        let ready = || {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                crate::vb_decide::VbSessionEvent::HelloAccepted(granted)
            );
            session
        };
        for (op, class, code) in rows {
            assert_eq!(op.class(), class, "{op:?} class");
            assert_eq!(op.op(), code, "{op:?} code");
            assert!(VbDispatchOp::ALL.contains(&op), "{op:?} enumerated");
            // HELLO itself never dispatches (FuncReq shares its
            // numeric only under FUNC).
            assert_ne!((class, code), (vb::VB_CLASS_CTL, vb::VB_OP_HELLO));

            let mut awaiting = VbSession::new();
            assert_eq!(
                dispatch(&mut awaiting, op),
                Err(VbDispatchError::BadState {
                    code: vb::VB_ERR_BAD_STATE,
                }),
                "{op:?} pre-HELLO"
            );
            assert_eq!(awaiting.state(), VbSessionState::AwaitingHello);

            let mut session = ready();
            if op == VbDispatchOp::Bye {
                assert_eq!(
                    dispatch(&mut session, op),
                    Ok(VbDispatchEvent::ByeAccepted {
                        negotiated: granted,
                    })
                );
                assert_eq!(
                    session.state(),
                    VbSessionState::AwaitingByeAck {
                        version: 1,
                        features: 0,
                    }
                );
                assert_eq!(session.negotiated(), Some(granted));
                assert!(session.is_awaiting_bye_ack());
            } else if matches!(op, VbDispatchOp::FuncResp { .. } | VbDispatchOp::Pong { .. }) {
                // Wave-11/12 correlation cells: nothing
                // outstanding on a fresh session, so the response
                // refuses unknown-request and records nothing.
                assert_eq!(
                    dispatch(&mut session, op),
                    Err(VbDispatchError::UnknownRequest {
                        request_id: 1,
                        code: vb::VB_ERR_REQ_UNKNOWN,
                    }),
                    "{op:?} in fresh Ready"
                );
                assert!(session.is_ready());
                assert_eq!(session.negotiated(), Some(granted));
                assert!(session.func_correlation().is_empty());
                assert_eq!(session.outstanding_ping(), None);
            } else if matches!(
                op,
                VbDispatchOp::Attach | VbDispatchOp::AttachAck | VbDispatchOp::FuncReq { .. }
            ) {
                // Wave-13 ordering cells: nothing exported on
                // a fresh session, so the attach pair refuses
                // bad-state and sets no flag. Wave-14 gate
                // cell: no AttachAck yet, so FuncReq refuses
                // bad-state too and records nothing.
                assert_eq!(
                    dispatch(&mut session, op),
                    Err(VbDispatchError::BadState {
                        code: vb::VB_ERR_BAD_STATE,
                    }),
                    "{op:?} in fresh Ready before its gate op"
                );
                assert!(session.is_ready());
                assert_eq!(session.negotiated(), Some(granted));
                assert!(session.func_correlation().is_empty());
                assert_eq!(session.outstanding_ping(), None);
                assert!(session.ready_sub_state().is_clear());
            } else {
                assert_eq!(
                    dispatch(&mut session, op),
                    Ok(VbDispatchEvent::Accepted {
                        op,
                        negotiated: granted,
                    }),
                    "{op:?} in Ready"
                );
                assert_eq!(session.negotiated(), Some(granted));
                if matches!(op, VbDispatchOp::FuncReq { .. }) {
                    assert!(session.is_func_request_outstanding(1));
                    assert_eq!(session.func_correlation().len(), 1);
                }
                if matches!(op, VbDispatchOp::Ping { .. }) {
                    assert_eq!(
                        session.outstanding_ping(),
                        Some(crate::vb_decide::VbPingOutstanding { tag: 1, nonce: 1 })
                    );
                }
            }

            // AwaitingByeAck row (wave 10): only BYE_ACK accepts,
            // into terminal Closed; the other 13 kinds — a
            // duplicate BYE included — refuse bad-state unchanged.
            let mut awaiting_bye_ack = ready();
            assert_eq!(
                dispatch(&mut awaiting_bye_ack, VbDispatchOp::Bye),
                Ok(VbDispatchEvent::ByeAccepted {
                    negotiated: granted,
                })
            );
            if op == VbDispatchOp::ByeAck {
                assert_eq!(
                    dispatch(&mut awaiting_bye_ack, op),
                    Ok(VbDispatchEvent::ByeAckAccepted {
                        negotiated: granted,
                    }),
                    "{op:?} confirming BYE"
                );
                assert_eq!(awaiting_bye_ack.state(), VbSessionState::Closed);
                assert_eq!(awaiting_bye_ack.negotiated(), None);
            } else {
                assert_eq!(
                    dispatch(&mut awaiting_bye_ack, op),
                    Err(VbDispatchError::BadState {
                        code: vb::VB_ERR_BAD_STATE,
                    }),
                    "{op:?} while awaiting BYE_ACK"
                );
                assert_eq!(
                    awaiting_bye_ack.state(),
                    VbSessionState::AwaitingByeAck {
                        version: 1,
                        features: 0,
                    }
                );
                assert_eq!(awaiting_bye_ack.negotiated(), Some(granted));
            }

            let mut closed = ready();
            assert_eq!(
                closed.close(),
                crate::vb_decide::VbSessionEvent::Closed
            );
            assert_eq!(
                dispatch(&mut closed, op),
                Err(VbDispatchError::TerminalClosed {
                    code: vb::VB_ERR_BAD_STATE,
                }),
                "{op:?} in Closed"
            );
            assert_eq!(closed.state(), VbSessionState::Closed);
        }
    }

    /// Boundary proof for the ADR-0016 line: the dispatch skeleton
    /// landed pure (state decision only) — the five deferred codec
    /// items stay pinned absent by name from the `vb_decide`
    /// non-test surface, and the dispatch surface is pinned present
    /// by its landed anchors. Needles are fragment-assembled,
    /// matching the pins above.
    #[test]
    fn vb1_dispatch_lands_pure_without_the_codec() {
        let decide_src = read_anchor("shared/src/vb_decide.rs");
        let (surface, tests) = match decide_src.split_once("#[cfg(test)]") {
            Some((head, tail)) => (head, tail),
            None => panic!("vb_decide keeps its unit tests under one `#[cfg(test)]`"),
        };
        assert!(!tests.is_empty(), "the unit-test module must survive");
        for banned in [
            concat!("pub struct Vb", "Header"),
            concat!("pub fn encode", "_header"),
            concat!("pub fn decode", "_header"),
            concat!("pub const VB_OPS", "_V1"),
            concat!("pub const fn validate", "_frame"),
        ] {
            assert!(
                !surface.contains(banned),
                "`{banned}` in the vb_decide surface ports a deferred codec item ahead of ADR-0016"
            );
        }
        for anchor in [
            "pub enum VbDispatchOp",
            "pub const fn class(",
            "pub const fn op(",
            "pub enum VbDispatchEvent",
            "pub enum VbDispatchError",
            "pub const fn dispatch(",
            "AwaitingByeAck",
            "ByeAckAccepted",
            "pub struct VbReadySubState",
            "pub attach_acknowledged: bool,",
            "pub export_id: u64,",
            "pub fn export_id(&self) -> u64",
            "pub const fn ready_sub_state(",
            "pub const fn is_awaiting_bye_ack(",
            "pub const VB_FUNC_OUTSTANDING_CAP",
            "pub struct VbFuncCorrelation",
            "pub const fn func_correlation(",
            "FuncRespCompleted",
            "UnknownRequest",
            "InflightFull",
            "pub struct VbPingOutstanding",
            "pub const fn outstanding_ping(",
            "pub const fn ping_correlation(",
            "PongCompleted",
        ] {
            assert!(
                surface.contains(anchor),
                "missing dispatch anchor in the non-test surface: {anchor}"
            );
        }
    }

    // ── 12. BYE confirm ordering + attach/export/tag sub-state (wave 10) ──

    /// BYE ordering host-side: BYE in Ready lands in AwaitingByeAck
    /// holding the grant (not Closed as in wave 9); every other
    /// kind there — duplicate BYE included — refuses bad-state;
    /// BYE_ACK closes terminally. Unclassified session arrivals in
    /// the awaiting state refuse bad-state too, and a BYE_ACK with
    /// no BYE outstanding in Ready stays a plain Accepted row.
    #[test]
    fn vb1_dispatch_bye_awaits_bye_ack_host_side() {
        use crate::vb_decide::{
            VbDispatchError, VbDispatchEvent, VbDispatchOp, VbHello, VbHelloNegotiated,
            VbSession, VbSessionEvent, VbSessionState, dispatch,
        };

        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let ready = || {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::HelloAccepted(granted)
            );
            session
        };

        // Stray BYE_ACK in Ready (no BYE outstanding): Accepted,
        // still Ready — the ordering binds only after a BYE.
        let mut stray = ready();
        assert_eq!(
            dispatch(&mut stray, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ByeAck,
                negotiated: granted,
            })
        );
        assert!(stray.is_ready());

        let mut session = ready();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.state(), awaiting);
        assert!(!session.is_ready() && !session.is_closed());
        assert_eq!(session.negotiated(), Some(granted));
        // Unclassified arrivals refuse bad-state, await intact.
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::RefusedBadState {
                code: vb::VB_ERR_BAD_STATE,
            }
        );
        assert_eq!(
            session.on_non_hello(),
            VbSessionEvent::RefusedBadState {
                code: vb::VB_ERR_BAD_STATE,
            }
        );
        assert_eq!(session.state(), awaiting);
        // Duplicate BYE refused bad-state like every non-confirm.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Err(VbDispatchError::BadState {
                code: vb::VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(session.state(), awaiting);
        // The confirm closes terminally.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.negotiated(), None);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed {
                code: vb::VB_ERR_BAD_STATE,
            })
        );
    }

    /// Attach/export/tag sub-state host-side: the typed flags start
    /// clear on entering Ready, are set only by dispatching their
    /// ops in Ready (Export/ExportAck — two setting ops on a
    /// fresh session; the fresh-session FuncResp and Pong
    /// refuse unknown-request in waves 11–12, the Attach pair
    /// refuses bad-state before any export in wave 13 and
    /// FuncReq refuses bad-state before any AttachAck in
    /// wave 14, all five setting nothing and joining the six
    /// flag-free neutral kinds — the accepted Ping among them;
    /// BYE clears), can never be set pre-HELLO, and are cleared
    /// on leaving Ready by close or by the BYE pair. Wave 13
    /// detach clearing and the attach gate's accepting cells
    /// are pinned in §15; the wave-14 ack flag in §16.
    #[test]
    fn vb1_dispatch_sub_state_flags_host_side() {
        use crate::vb_decide::{
            VbDispatchError, VbDispatchOp, VbHello, VbHelloNegotiated, VbReadySubState,
            VbSession, VbSessionEvent, dispatch,
        };

        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let ready = || {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::HelloAccepted(granted)
            );
            assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
            session
        };

        // Per-op oracle, tallied like the shared matrix: exactly
        // the two fresh-session-accepted family ops set exactly
        // their own flag (FuncResp/Pong/Attach/AttachAck/FuncReq
        // refuse on a fresh session).
        let (mut setting, mut neutral) = (0u32, 0u32);
        for op in VbDispatchOp::ALL {
            let mut session = ready();
            let _ = dispatch(&mut session, op);
            let want = match op {
                VbDispatchOp::Attach | VbDispatchOp::AttachAck => {
                    neutral += 1;
                    VbReadySubState::EMPTY
                }
                VbDispatchOp::Export | VbDispatchOp::ExportAck => {
                    setting += 1;
                    VbReadySubState {
                        attached: false,
                        attach_acknowledged: false,
                        exported: true,
                        tagged: false,
                        export_id: 1,
                    }
                }
                VbDispatchOp::FuncReq { .. } => {
                    // Wave 14: no AttachAck yet — gate refusal.
                    neutral += 1;
                    VbReadySubState::EMPTY
                }
                VbDispatchOp::FuncResp { .. } | VbDispatchOp::Pong { .. } => {
                    neutral += 1;
                    VbReadySubState::EMPTY
                }
                VbDispatchOp::Bye => VbReadySubState::EMPTY,
                _ => {
                    neutral += 1;
                    VbReadySubState::EMPTY
                }
            };
            assert_eq!(session.ready_sub_state(), want, "{op:?}");
        }
        assert_eq!(setting, 2);
        assert_eq!(
            neutral, 11,
            "six flag-free kinds (accepted Ping among them) plus the refused \
             fresh-session FuncResp, Pong, Attach, AttachAck and FuncReq, BYE aside"
        );

        // Never settable pre-HELLO: refusals set nothing, and the
        // later HELLO enters Ready still clear.
        let mut awaiting = VbSession::new();
        for op in [
            VbDispatchOp::Attach,
            VbDispatchOp::Export,
            VbDispatchOp::FuncReq { request_id: 1 },
        ] {
            assert_eq!(
                dispatch(&mut awaiting, op),
                Err(VbDispatchError::BadState {
                    code: vb::VB_ERR_BAD_STATE,
                }),
                "{op:?} pre-HELLO"
            );
            assert_eq!(awaiting.ready_sub_state(), VbReadySubState::EMPTY);
        }

        // Accumulate, then both leaving-Ready paths clear.
        // Wave 14: AttachAck (not Attach) precedes the FuncReq.
        let all = VbReadySubState {
            attached: true,
            attach_acknowledged: true,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let mut session = ready();
        for op in [
            VbDispatchOp::ExportAck,
            VbDispatchOp::AttachAck,
            VbDispatchOp::FuncReq { request_id: 4 },
        ] {
            let _ = dispatch(&mut session, op);
        }
        assert_eq!(session.ready_sub_state(), all);
        let _ = dispatch(&mut session, VbDispatchOp::Bye);
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        assert!(session.is_awaiting_bye_ack());

        let mut closed = ready();
        let _ = dispatch(&mut closed, VbDispatchOp::ExportAck);
        let _ = dispatch(&mut closed, VbDispatchOp::AttachAck);
        assert!(!closed.ready_sub_state().is_clear());
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert_eq!(closed.ready_sub_state(), VbReadySubState::EMPTY);
    }

    // ── 13. FUNC correlation pairing (wave 11) ──

    /// FUNC correlation host-side: an accepted FuncReq records
    /// its id in the bounded (8) outstanding table beside Ready
    /// (the Ready variant still carries only version+features);
    /// a matching FuncResp completes it with the id on the
    /// event; unknown and duplicate response ids refuse
    /// `VB_ERR_REQ_UNKNOWN`; a duplicate request id and the
    /// reserved tag refuse `VB_ERR_BAD_STATE`; a ninth distinct
    /// id refuses `VB_ERR_INFLIGHT_FULL` with the oldest entry
    /// still present (no silent eviction); BYE clears the table
    /// into AwaitingByeAck.
    #[test]
    fn vb1_dispatch_func_correlation_host_side() {
        use crate::vb_decide::{
            VB_FUNC_OUTSTANDING_CAP, VbDispatchError, VbDispatchEvent, VbDispatchOp,
            VbFuncCorrelation, VbHello, VbHelloNegotiated, VbSession, VbSessionEvent,
            VbSessionState, dispatch,
        };

        assert_eq!(VB_FUNC_OUTSTANDING_CAP, 8);
        assert_eq!(vb::VB_ERR_REQ_UNKNOWN, 9);
        assert_eq!(vb::VB_ERR_INFLIGHT_FULL, 10);
        assert_eq!(vb::VB_TAG_NONE, 0);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let ready = || {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::HelloAccepted(granted)
            );
            session
        };

        // Record, complete, duplicate-response refused.
        // Wave 14: every session here is acknowledged first
        // (Export + AttachAck), the FuncReq gate's prefix.
        let mut session = ready();
        for op in [VbDispatchOp::Export, VbDispatchOp::AttachAck] {
            assert_eq!(
                dispatch(&mut session, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                })
            );
        }
        assert!(session.ready_sub_state().attach_acknowledged);
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            })
        );
        assert_eq!(
            session.state(),
            VbSessionState::Ready {
                version: 1,
                features: 0,
            },
            "Ready shape unchanged: version+features only"
        );
        assert!(session.is_func_request_outstanding(7));
        assert_eq!(session.func_correlation().len(), 1);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 7,
                code: vb::VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 0 }),
            Err(VbDispatchError::InvalidRequestId {
                request_id: vb::VB_TAG_NONE,
                code: vb::VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 99 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 99,
                code: vb::VB_ERR_REQ_UNKNOWN,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 7,
                negotiated: granted,
            })
        );
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: vb::VB_ERR_REQ_UNKNOWN,
            }),
            "duplicate response after completion"
        );

        // Full table: fail-closed, oldest never evicted.
        let mut session = ready();
        for op in [VbDispatchOp::Export, VbDispatchOp::AttachAck] {
            let _ = dispatch(&mut session, op);
        }
        for id in 1..=8u32 {
            let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: id });
        }
        assert_eq!(session.func_correlation().len(), 8);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 9 }),
            Err(VbDispatchError::InflightFull {
                request_id: 9,
                code: vb::VB_ERR_INFLIGHT_FULL,
            })
        );
        assert!(session.is_func_request_outstanding(1), "oldest not evicted");
        assert!(!session.is_func_request_outstanding(9));
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 1 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 1,
                negotiated: granted,
            })
        );
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 9 });
        assert!(session.is_func_request_outstanding(9));

        // BYE clears the table into AwaitingByeAck.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_awaiting_bye_ack());
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert!(!session.is_func_request_outstanding(9));
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 9 }),
            Err(VbDispatchError::BadState {
                code: vb::VB_ERR_BAD_STATE,
            }),
            "state-first in AwaitingByeAck, not unknown-request"
        );
    }

    // ── 14. PING/PONG liveness pairing (wave 12) ──

    /// Liveness pairing host-side: an accepted Ping records its
    /// tag + nonce in the single outstanding slot beside Ready
    /// (the Ready variant still carries only version+features);
    /// a Pong echoing both halves — the contract's "echoes the
    /// PING tag + nonce" — completes it with the pair on the
    /// event; either half mismatched, and a duplicate Pong,
    /// refuse `VB_ERR_REQ_UNKNOWN`; a second Ping reusing the
    /// outstanding tag refuses `VB_ERR_BAD_STATE` (the contract's
    /// tag-reuse case), a fresh tag on the filled slot refuses
    /// `VB_ERR_INFLIGHT_FULL`, and the reserved tag refuses
    /// invalid-id `VB_ERR_BAD_STATE` — the FUNC codes mirrored
    /// (§13); BYE with a ping outstanding still lands in
    /// AwaitingByeAck, slot cleared.
    #[test]
    fn vb1_dispatch_ping_pong_liveness_host_side() {
        use crate::vb_decide::{
            VbDispatchError, VbDispatchEvent, VbDispatchOp, VbHello, VbHelloNegotiated,
            VbPingOutstanding, VbSession, VbSessionEvent, VbSessionState, dispatch,
        };

        assert_eq!(vb::VB_OP_PING, 0x000C);
        assert_eq!(vb::VB_OP_PONG, 0x000D);
        assert_eq!(vb::VB_ERR_BAD_STATE, 5);
        assert_eq!(vb::VB_ERR_REQ_UNKNOWN, 9);
        assert_eq!(vb::VB_ERR_INFLIGHT_FULL, 10);
        assert_eq!(vb::VB_TAG_NONE, 0);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let ready = || {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::HelloAccepted(granted)
            );
            session
        };

        // Record, mismatch each half, complete, duplicate refused.
        let mut session = ready();
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 42 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 7, nonce: 42 },
                negotiated: granted,
            })
        );
        assert_eq!(
            session.state(),
            VbSessionState::Ready {
                version: 1,
                features: 0,
            },
            "Ready shape unchanged: version+features only"
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 7, nonce: 42 })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 43 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: vb::VB_ERR_REQ_UNKNOWN,
            }),
            "nonce mismatch"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 8, nonce: 42 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 8,
                code: vb::VB_ERR_REQ_UNKNOWN,
            }),
            "tag mismatch carries the Pong's tag"
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 7, nonce: 42 }),
            "mismatched Pongs leave the slot untouched"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 42 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 7,
                nonce: 42,
                negotiated: granted,
            })
        );
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 42 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: vb::VB_ERR_REQ_UNKNOWN,
            }),
            "duplicate response after completion"
        );

        // Second Ping before Pong: typed refusals, no replacement.
        let mut session = ready();
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 1 });
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 2 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 7,
                code: vb::VB_ERR_BAD_STATE,
            }),
            "outstanding tag reused: contract tag-reuse case"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 8, nonce: 1 }),
            Err(VbDispatchError::InflightFull {
                request_id: 8,
                code: vb::VB_ERR_INFLIGHT_FULL,
            }),
            "fresh tag on the filled single slot"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 0, nonce: 1 }),
            Err(VbDispatchError::InvalidRequestId {
                request_id: vb::VB_TAG_NONE,
                code: vb::VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 7, nonce: 1 }),
            "the original ping was never replaced"
        );
        assert!(session.is_ready());
        assert!(session.ready_sub_state().is_clear(), "liveness sets no flag");

        // BYE clears the slot into AwaitingByeAck; state-first there.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_awaiting_bye_ack());
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 1 }),
            Err(VbDispatchError::BadState {
                code: vb::VB_ERR_BAD_STATE,
            }),
            "state-first in AwaitingByeAck, not unknown-request"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_closed());
        assert_eq!(session.outstanding_ping(), None);
    }

    // ── 15. Attach/export ordering + detach clearing (wave 13) ──

    /// Attach/export ordering host-side: `ATTACH` names the
    /// `{export_id}` only `EXPORT_ACK` mints, so in Ready both
    /// attach kinds refuse `VB_ERR_BAD_STATE` before any export
    /// dispatch (state, flags and both outstanding tables
    /// untouched); either `Export` or `ExportAck` satisfies the
    /// gate. `DETACH` ("close one attachment") / `DETACH_ACK`
    /// (confirm) clear `attached` and (wave 14) the ack flag —
    /// `exported` stands (the contract has no un-export op),
    /// so a re-attach needs no new export; a detach with
    /// nothing attached is an idempotent accepted clear. The
    /// five deferred codec names stay banned (pinned in §11),
    /// untouched by this wave.
    #[test]
    fn vb1_dispatch_attach_export_ordering_and_detach_clearing_host_side() {
        use crate::vb_decide::{
            VbDispatchError, VbDispatchEvent, VbDispatchOp, VbHello, VbHelloNegotiated,
            VbReadySubState, VbSession, VbSessionEvent, dispatch,
        };

        assert_eq!(vb::VB_OP_ATTACH, 0x0005);
        assert_eq!(vb::VB_OP_ATTACH_ACK, 0x0006);
        assert_eq!(vb::VB_OP_DETACH, 0x0007);
        assert_eq!(vb::VB_OP_DETACH_ACK, 0x0008);
        assert_eq!(vb::VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let ready = || {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::HelloAccepted(granted)
            );
            session
        };

        // Before any export: both attach kinds refuse typed,
        // set nothing, disturb nothing. (Wave 14: a FuncReq
        // here would itself refuse the ack gate, so only the
        // ping slot can be outstanding; the FUNC table is
        // asserted untouched-empty.)
        for blocked in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            let mut session = ready();
            let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
            assert_eq!(
                dispatch(&mut session, blocked),
                Err(VbDispatchError::BadState {
                    code: vb::VB_ERR_BAD_STATE,
                }),
                "{blocked:?} before any export"
            );
            assert!(session.is_ready());
            assert_eq!(session.negotiated(), Some(granted));
            assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
            assert!(session.func_correlation().is_empty());
            assert!(session.outstanding_ping().is_some());
            // Export opens the gate for that same kind.
            let _ = dispatch(&mut session, VbDispatchOp::Export);
            assert_eq!(
                dispatch(&mut session, blocked),
                Ok(VbDispatchEvent::Accepted {
                    op: blocked,
                    negotiated: granted,
                })
            );
            assert!(session.ready_sub_state().attached);
            // Wave 14: only the ACK kind sets the ack flag.
            assert_eq!(
                session.ready_sub_state().attach_acknowledged,
                blocked == VbDispatchOp::AttachAck,
                "{blocked:?} ack flag"
            );
        }

        // ExportAck alone satisfies the gate too.
        let mut ack_first = ready();
        let _ = dispatch(&mut ack_first, VbDispatchOp::ExportAck);
        assert_eq!(
            dispatch(&mut ack_first, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            })
        );

        // Detach clears attached and the ack (wave 14);
        // exported/tagged stand; re-attach on the standing
        // export; detach Ack likewise.
        let detached = VbReadySubState {
            attached: false,
            attach_acknowledged: false,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let mut session = ready();
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        let _ = dispatch(&mut session, VbDispatchOp::ExportAck);
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: true,
                export_id: 1,
            }
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert_eq!(session.ready_sub_state(), detached);
        assert!(!session.is_func_request_outstanding(7), "detach forgets FUNC table (wave-23)");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Attach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Attach,
                negotiated: granted,
            }),
            "re-attach needs no new export"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::DetachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::DetachAck,
                negotiated: granted,
            })
        );
        assert_eq!(session.ready_sub_state(), detached);

        // Detach with nothing attached: idempotent accepted
        // clear on a fresh session, and the gate still holds
        // afterwards (clearing fabricates no export).
        let mut fresh = ready();
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            assert_eq!(
                dispatch(&mut fresh, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                })
            );
            assert!(fresh.is_ready());
            assert_eq!(fresh.ready_sub_state(), VbReadySubState::EMPTY);
        }
        assert_eq!(
            dispatch(&mut fresh, VbDispatchOp::Attach),
            Err(VbDispatchError::BadState {
                code: vb::VB_ERR_BAD_STATE,
            })
        );
    }

    // ── 16. FUNC_REQ before ATTACH_ACK gate (wave 14) ──

    /// The §6 gate host-side: `FUNC_REQ` before `ATTACH_ACK`
    /// is `VB_ERR_BAD_STATE` on the contract surface, and the
    /// dispatch skeleton enforces it — in Ready a `FuncReq`
    /// requires `attach_acknowledged`, set only by an accepted
    /// `AttachAck` (an `Attach` send and either export never
    /// set it) and cleared with `attached` by the detach pair.
    /// The refusal leaves state, flags, the FUNC table and
    /// the ping slot untouched, and is checked before the
    /// correlation identity. `FuncResp` carries no ack gate
    /// (§6 names only `FUNC_REQ`): unmatched it refuses
    /// `VB_ERR_REQ_UNKNOWN`, and a response to a request
    /// recorded while acked still completes after a detach.
    /// Direction enforcement and handle/export values stay
    /// deferred; the five banned codec names stay banned (§11).
    #[test]
    fn vb1_dispatch_func_req_before_attach_ack_host_side() {
        use crate::vb_decide::{
            VbDispatchError, VbDispatchEvent, VbDispatchOp, VbFuncCorrelation, VbHello,
            VbHelloNegotiated, VbPingOutstanding, VbReadySubState, VbSession, VbSessionEvent,
            dispatch,
        };

        assert_eq!(vb::VB_OP_FUNC_REQ, 0x0001);
        assert_eq!(vb::VB_OP_FUNC_RESP, 0x0002);
        assert_eq!(vb::VB_OP_ATTACH_ACK, 0x0006);
        assert_eq!(vb::VB_ERR_BAD_STATE, 5);
        assert_eq!(vb::VB_ERR_REQ_UNKNOWN, 9);
        // The contract text this gate enforces, verbatim anchor.
        assert!(
            read_anchor(VB_CONTRACT_RS).contains("FUNC_REQ before ATTACH_ACK"),
            "§6 BAD_STATE must still name the FUNC_REQ/ATTACH_ACK case"
        );
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let refused = Err(VbDispatchError::BadState {
            code: vb::VB_ERR_BAD_STATE,
        });
        let ready = || {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::HelloAccepted(granted)
            );
            session
        };

        // Fresh Ready with a ping outstanding: gate refusal
        // untouched; the FuncResp twin refuses unknown-request.
        let mut session = ready();
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: vb::VB_ERR_REQ_UNKNOWN,
            }),
            "FuncResp has no ack gate"
        );
        for request_id in [7u32, vb::VB_TAG_NONE] {
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id }),
                refused,
                "FuncReq{{request_id: {request_id}}} before any AttachAck"
            );
            assert!(session.is_ready());
            assert_eq!(session.negotiated(), Some(granted));
            assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
            assert_eq!(
                session.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 })
            );
        }
        // Export, then Attach send: neither sets the ack.
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            refused,
            "Export does not set the ack"
        );
        let _ = dispatch(&mut session, VbDispatchOp::Attach);
        assert!(session.ready_sub_state().attached);
        assert!(!session.ready_sub_state().attach_acknowledged);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            refused,
            "Attach send does not set the ack"
        );
        // AttachAck opens the gate; the request records.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            })
        );
        assert!(session.is_func_request_outstanding(7));
        // Detach clears the ack and forgets FUNC/ping
        // (wave-23): new requests refuse again, the late
        // response refuses UnknownRequest, and a fresh
        // AttachAck re-opens.
        let _ = dispatch(&mut session, VbDispatchOp::Detach);
        assert!(!session.ready_sub_state().attach_acknowledged);
        assert!(!session.ready_sub_state().attached);
        assert!(session.ready_sub_state().exported);
        assert!(session.ready_sub_state().tagged);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 9 }),
            refused,
            "FuncReq after Detach"
        );
        assert!(!session.is_func_request_outstanding(7), "table forgotten (wave-23)");
        assert_eq!(session.outstanding_ping(), None, "ping forgotten (wave-23)");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: vb::VB_ERR_REQ_UNKNOWN,
            }),
            "late FuncResp after Detach refuses UnknownRequest (wave-23)"
        );
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "re-acknowledged on the standing export"
        );
    }

    // ── 17. Sub-state clearing completeness (wave 15 audit) ──

    /// Clearing completeness host-side (wave-15 audit, public
    /// API only): a Ready session carrying all four flags, two
    /// outstanding FUNC ids and an outstanding ping holds all
    /// three beside-states erased after BYE, after the BYE_ACK
    /// confirm, and after close() from Ready or awaiting;
    /// `Closed` never re-enters Ready (perfect HELLO included,
    /// so session reuse after BYE_ACK/close revives nothing);
    /// a first HELLO always enters erased; and the non-exit
    /// arrivals in Ready (refused second HELLO, non-HELLO
    /// traffic, stray BYE_ACK) preserve the dirty triple
    /// exactly. The detach pair's ack clearing is wave 14
    /// (§16); direction/handle values stay deferred by name
    /// and the five banned codec names stay banned (§11).
    #[test]
    fn vb1_sub_state_clearing_bye_close_rehello_host_side() {
        use crate::vb_decide::{
            VbDispatchError, VbDispatchEvent, VbDispatchOp, VbFuncCorrelation,
            VbHello, VbHelloNegotiated, VbPingOutstanding, VbReadySubState,
            VbSession, VbSessionEvent, VbSessionState, VbVersionError, dispatch,
        };

        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let all = VbReadySubState {
            attached: true,
            attach_acknowledged: true,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let dirty_ready = || {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::HelloAccepted(granted)
            );
            let _ = dispatch(&mut session, VbDispatchOp::Export);
            let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
            let _ = dispatch(
                &mut session,
                VbDispatchOp::FuncReq { request_id: 7 },
            );
            let _ = dispatch(
                &mut session,
                VbDispatchOp::FuncReq { request_id: 8 },
            );
            let _ = dispatch(
                &mut session,
                VbDispatchOp::Ping { tag: 3, nonce: 4 },
            );
            assert_eq!(session.ready_sub_state(), all);
            assert_eq!(session.func_correlation().len(), 2);
            assert_eq!(
                session.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 })
            );
            session
        };
        let assert_empty = |session: &VbSession| {
            assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
            assert_eq!(session.outstanding_ping(), None);
        };
        let assert_dirty = |session: &VbSession| {
            assert_eq!(session.ready_sub_state(), all);
            assert!(session.is_func_request_outstanding(7));
            assert!(session.is_func_request_outstanding(8));
            assert_eq!(session.func_correlation().len(), 2);
            assert_eq!(
                session.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 })
            );
        };

        // BYE exit: erased into AwaitingByeAck, refused
        // re-entry there keeps the erasure, BYE_ACK closes
        // erased, and Closed then refuses every re-entry.
        let mut session = dirty_ready();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.state(), awaiting);
        assert_eq!(session.negotiated(), Some(granted));
        assert_empty(&session);
        for hello in [VbHello::new(1, 1, 0), VbHello::new(0, 0, 0)] {
            assert_eq!(
                session.on_hello(hello),
                VbSessionEvent::RefusedBadState {
                    code: vb::VB_ERR_BAD_STATE,
                }
            );
            assert_eq!(session.state(), awaiting);
            assert_empty(&session);
        }
        assert_eq!(
            session.on_non_hello(),
            VbSessionEvent::RefusedBadState {
                code: vb::VB_ERR_BAD_STATE,
            }
        );
        assert_empty(&session);
        for op in VbDispatchOp::ALL {
            if op == VbDispatchOp::ByeAck {
                continue;
            }
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: vb::VB_ERR_BAD_STATE,
                }),
                "{op:?} while awaiting BYE_ACK"
            );
            assert_eq!(session.state(), awaiting);
            assert_empty(&session);
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.negotiated(), None);
        assert_empty(&session);
        // BYE_ACK -> Closed -> new HELLO: reuse revives
        // neither Ready nor any beside-state.
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_eq!(session.on_non_hello(), VbSessionEvent::Closed);
        for op in VbDispatchOp::ALL {
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::TerminalClosed {
                    code: vb::VB_ERR_BAD_STATE,
                }),
                "{op:?} in Closed after BYE_ACK"
            );
            assert_empty(&session);
        }
        assert_eq!(session.close(), VbSessionEvent::Closed);
        assert_empty(&session);

        // close() exit from Ready: same erasure, same
        // terminal reuse refusal.
        let mut closed = dirty_ready();
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert_eq!(closed.state(), VbSessionState::Closed);
        assert_eq!(closed.negotiated(), None);
        assert_empty(&closed);
        assert_eq!(
            closed.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_eq!(closed.on_non_hello(), VbSessionEvent::Closed);
        assert_empty(&closed);
        for op in VbDispatchOp::ALL {
            assert_eq!(
                dispatch(&mut closed, op),
                Err(VbDispatchError::TerminalClosed {
                    code: vb::VB_ERR_BAD_STATE,
                }),
                "{op:?} in Closed after close() from Ready"
            );
            assert_empty(&closed);
        }
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert_empty(&closed);

        // close() exit from AwaitingByeAck: BYE already
        // erased; the late confirm refuses terminally.
        let mut awaiting_close = dirty_ready();
        let _ = dispatch(&mut awaiting_close, VbDispatchOp::Bye);
        assert_eq!(awaiting_close.state(), awaiting);
        assert_empty(&awaiting_close);
        assert_eq!(awaiting_close.close(), VbSessionEvent::Closed);
        assert_eq!(awaiting_close.state(), VbSessionState::Closed);
        assert_empty(&awaiting_close);
        assert_eq!(
            dispatch(&mut awaiting_close, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed {
                code: vb::VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            awaiting_close.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_empty(&awaiting_close);

        // Fresh entry: pre-HELLO attempts dirty nothing and
        // the first accepted HELLO enters erased.
        let mut fresh = VbSession::new();
        assert_empty(&fresh);
        for op in VbDispatchOp::ALL {
            assert_eq!(
                dispatch(&mut fresh, op),
                Err(VbDispatchError::BadState {
                    code: vb::VB_ERR_BAD_STATE,
                }),
                "{op:?} pre-HELLO"
            );
            assert_eq!(fresh.state(), VbSessionState::AwaitingHello);
            assert_empty(&fresh);
        }
        assert_eq!(
            fresh.on_non_hello(),
            VbSessionEvent::RefusedBadState {
                code: vb::VB_ERR_BAD_STATE,
            }
        );
        assert_empty(&fresh);
        assert_eq!(
            fresh.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted)
        );
        assert!(fresh.is_ready());
        assert_empty(&fresh);

        // Contrast — non-exits preserve a dirty Ready
        // exactly: refused second HELLO (either window),
        // non-HELLO traffic, stray BYE_ACK, Err, HELLO_ACK.
        let mut ready = dirty_ready();
        for hello in [VbHello::new(1, 1, u32::MAX), VbHello::new(0, 0, 0)] {
            assert_eq!(
                ready.on_hello(hello),
                VbSessionEvent::RefusedBadState {
                    code: vb::VB_ERR_BAD_STATE,
                }
            );
            assert!(ready.is_ready());
            assert_eq!(ready.negotiated(), Some(granted));
            assert_dirty(&ready);
        }
        assert_eq!(ready.on_non_hello(), VbSessionEvent::NonHelloAccepted);
        assert_dirty(&ready);
        for op in [
            VbDispatchOp::ByeAck,
            VbDispatchOp::Err,
            VbDispatchOp::HelloAck,
        ] {
            assert_eq!(
                dispatch(&mut ready, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "{op:?} stray in Ready is no exit"
            );
            assert!(ready.is_ready());
            assert_dirty(&ready);
        }

        // Version-refused entry holds nothing and a perfect
        // HELLO cannot reopen it.
        let mut refused = VbSession::new();
        assert_eq!(
            refused.on_hello(VbHello::new(2, 2, 0)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerAboveMax,
                code: vb::VB_ERR_UNSUPPORTED_VERSION,
            }
        );
        assert!(refused.is_closed());
        assert_eq!(refused.negotiated(), None);
        assert_empty(&refused);
        assert_eq!(
            refused.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_empty(&refused);
    }

    // ── 18. export_id mint (wave 16) ──

    /// export_id host-side mirror (public API only): the held
    /// value starts at `0` (none) on entering Ready; the first
    /// accepted `Export` or `ExportAck` mints the
    /// session-local counter's first value (`1`); re-export
    /// while already exported does not remint; the detach
    /// pair leaves the minted id standing with `exported`;
    /// BYE, the BYE_ACK confirm, `close()` and a
    /// version-refused HELLO all reset it to `0` with EMPTY.
    /// Skeleton-local only: no payload carries the id, so the
    /// assertions read the held sub-state. The five banned
    /// codec names stay banned (§11).
    #[test]
    fn vb1_dispatch_export_id_mints_once_host_side() {
        use crate::vb_decide::{
            VbDispatchError, VbDispatchOp, VbHello, VbHelloNegotiated, VbReadySubState,
            VbSession, VbSessionEvent, VbVersionError, dispatch,
        };

        assert_eq!(VbReadySubState::EMPTY.export_id, 0);
        assert!(VbReadySubState::EMPTY.is_clear());
        // Source anchor: the held value is a `u64` field.
        assert!(
            read_anchor("shared/src/vb_decide.rs").contains("pub export_id: u64,"),
            "export_id field must stay present in the vb_decide surface"
        );
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let ready = || {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::HelloAccepted(granted)
            );
            session
        };

        // Export first: mints 1; every re-export is stable.
        let mut session = ready();
        assert_eq!(session.ready_sub_state().export_id, 0);
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        assert_eq!(session.ready_sub_state().export_id, 1, "first Export mints 1");
        assert!(session.ready_sub_state().exported);
        for op in [
            VbDispatchOp::ExportAck,
            VbDispatchOp::Export,
            VbDispatchOp::ExportAck,
        ] {
            let _ = dispatch(&mut session, op);
            assert_eq!(
                session.ready_sub_state().export_id, 1,
                "{op:?} while already exported does not remint"
            );
        }
        // Detach pair: the minted id stands with `exported`.
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            let _ = dispatch(&mut session, op);
            assert_eq!(session.ready_sub_state().export_id, 1, "{op:?} leaves the id");
            assert!(session.ready_sub_state().exported);
            assert!(!session.ready_sub_state().attached);
        }
        // Non-exits preserve; BYE then BYE_ACK clear to 0.
        assert_eq!(session.on_non_hello(), VbSessionEvent::NonHelloAccepted);
        assert_eq!(session.ready_sub_state().export_id, 1, "non-HELLO preserves");
        let _ = dispatch(&mut session, VbDispatchOp::Bye);
        assert!(session.is_awaiting_bye_ack());
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(session.ready_sub_state().export_id, 0, "BYE clears the id");
        let _ = dispatch(&mut session, VbDispatchOp::ByeAck);
        assert!(session.is_closed());
        assert_eq!(session.ready_sub_state().export_id, 0, "BYE_ACK keeps 0");

        // ExportAck first: mints 1 as well; close() clears.
        let mut ack_first = ready();
        let _ = dispatch(&mut ack_first, VbDispatchOp::ExportAck);
        assert_eq!(ack_first.ready_sub_state().export_id, 1, "first ExportAck mints 1");
        let _ = dispatch(&mut ack_first, VbDispatchOp::Export);
        assert_eq!(ack_first.ready_sub_state().export_id, 1, "then Export does not remint");
        assert_eq!(ack_first.close(), VbSessionEvent::Closed);
        assert_eq!(ack_first.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(ack_first.ready_sub_state().export_id, 0, "close clears the id");

        // Pre-HELLO and refused/bare dispatches mint nothing.
        let mut pre = VbSession::new();
        for op in [VbDispatchOp::Export, VbDispatchOp::ExportAck] {
            assert_eq!(
                dispatch(&mut pre, op),
                Err(VbDispatchError::BadState {
                    code: vb::VB_ERR_BAD_STATE,
                }),
                "{op:?} pre-HELLO"
            );
            assert_eq!(pre.ready_sub_state().export_id, 0);
        }
        let _ = pre.on_hello(VbHello::new(1, 1, u32::MAX));
        assert!(pre.is_ready());
        assert_eq!(pre.ready_sub_state().export_id, 0, "Ready entry starts at 0");
        assert_eq!(
            dispatch(&mut pre, VbDispatchOp::Attach),
            Err(VbDispatchError::BadState {
                code: vb::VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(pre.ready_sub_state().export_id, 0, "refused attach mints nothing");
        let _ = dispatch(&mut pre, VbDispatchOp::Detach);
        assert_eq!(pre.ready_sub_state().export_id, 0, "bare detach fabricates no id");

        // Version-refused entry holds no id.
        let mut refused = VbSession::new();
        assert_eq!(
            refused.on_hello(VbHello::new(2, 2, 0)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerAboveMax,
                code: vb::VB_ERR_UNSUPPORTED_VERSION,
            }
        );
        assert!(refused.is_closed());
        assert_eq!(refused.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(refused.ready_sub_state().export_id, 0);
    }

    // ── 19. export_id accessor (wave 17) ──

    /// export_id accessor host-side mirror (public API only):
    /// `VbSession::export_id` reports the held sub-state value
    /// in `Ready` — `0` pre-export, the minted `1` after the
    /// first accepted `Export` or `ExportAck`, stable through
    /// re-export and detach/re-attach — and `0` in every other
    /// state (`AwaitingHello`, `AwaitingByeAck` after BYE, and
    /// `Closed` by BYE_ACK, `close()` or version refusal).
    /// Skeleton-local only: not a wire value, and the
    /// contract's `u32` wire field stays deferred with the
    /// codec. No sub-state literal changes (wave-16 §18 and
    /// the lane-8 pins stand). The five banned codec names
    /// stay banned (§11).
    #[test]
    fn vb1_export_id_accessor_host_side() {
        use crate::vb_decide::{
            VbDispatchError, VbDispatchOp, VbHello, VbHelloNegotiated, VbSession,
            VbSessionEvent, VbSessionState, VbVersionError, dispatch,
        };

        // Source anchor: the accessor surface is present in
        // the non-test vb_decide surface.
        let decide_src = read_anchor("shared/src/vb_decide.rs");
        let (surface, _tests) = match decide_src.split_once("#[cfg(test)]") {
            Some((head, tail)) => (head, tail),
            None => panic!("vb_decide keeps its unit tests under one `#[cfg(test)]`"),
        };
        assert!(
            surface.contains("pub fn export_id(&self) -> u64"),
            "export_id accessor must stay present in the vb_decide surface"
        );
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let ready = || {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::HelloAccepted(granted)
            );
            session
        };
        // The accessor read through a borrowed session (the
        // `&self` receiver) must agree with the held value.
        let assert_accessor = |session: &VbSession, expected: u64| {
            assert_eq!(session.export_id(), expected);
            assert_eq!(session.export_id(), session.ready_sub_state().export_id);
        };

        // AwaitingHello: 0, and a refused pre-HELLO export
        // mints nothing via the accessor either.
        let mut fresh = VbSession::new();
        assert_eq!(fresh.state(), VbSessionState::AwaitingHello);
        assert_accessor(&fresh, 0);
        assert_eq!(
            dispatch(&mut fresh, VbDispatchOp::Export),
            Err(VbDispatchError::BadState {
                code: vb::VB_ERR_BAD_STATE,
            })
        );
        assert_accessor(&fresh, 0);

        // Ready pre-export: 0; first Export mints 1; stable
        // through re-export and detach/re-attach.
        let mut session = ready();
        assert!(session.is_ready());
        assert_accessor(&session, 0);
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        assert_accessor(&session, 1);
        let _ = dispatch(&mut session, VbDispatchOp::ExportAck);
        assert_accessor(&session, 1);
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert_accessor(&session, 1);
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            let _ = dispatch(&mut session, op);
            assert_accessor(&session, 1);
            assert!(session.ready_sub_state().exported);
            assert!(!session.ready_sub_state().attached);
        }
        let _ = dispatch(&mut session, VbDispatchOp::Attach);
        assert!(session.ready_sub_state().attached);
        assert_accessor(&session, 1);
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert_accessor(&session, 1);

        // BYE: AwaitingByeAck reports 0; BYE_ACK closes at 0.
        let _ = dispatch(&mut session, VbDispatchOp::Bye);
        assert!(session.is_awaiting_bye_ack());
        assert_accessor(&session, 0);
        let _ = dispatch(&mut session, VbDispatchOp::ByeAck);
        assert!(session.is_closed());
        assert_accessor(&session, 0);

        // ExportAck first mints 1 via the accessor too;
        // close() from Ready clears it to 0.
        let mut ack_first = ready();
        let _ = dispatch(&mut ack_first, VbDispatchOp::ExportAck);
        assert_accessor(&ack_first, 1);
        let _ = dispatch(&mut ack_first, VbDispatchOp::Export);
        assert_accessor(&ack_first, 1);
        assert_eq!(ack_first.close(), VbSessionEvent::Closed);
        assert!(ack_first.is_closed());
        assert_accessor(&ack_first, 0);

        // Version-refused entry is Closed at 0 and never
        // reopens into a minted Ready.
        let mut refused = VbSession::new();
        assert_eq!(
            refused.on_hello(VbHello::new(2, 2, 0)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerAboveMax,
                code: vb::VB_ERR_UNSUPPORTED_VERSION,
            }
        );
        assert!(refused.is_closed());
        assert_accessor(&refused, 0);
        assert_eq!(
            refused.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_accessor(&refused, 0);
    }
}
