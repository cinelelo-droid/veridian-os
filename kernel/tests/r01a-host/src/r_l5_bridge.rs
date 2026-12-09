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
//!   session machine stays deferred per ADR-0016 (Wave-2 ruling: LDD
//!   guest daemon + vbridge wire stay deferred), so there is no
//!   `Session` on this line. The same refusal is pinned here through
//!   the static gate the accepter implements: a v1 session asking for
//!   `PROC` is `VB_ERR_UNSUPPORTED_VERSION` from `export_permitted`,
//!   and an unknown class is `VB_ERR_UNKNOWN_OP`. Re-attach the
//!   session-driven pin verbatim from the origin branch when a
//!   `vbridge` session machine lands on this line.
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
}
