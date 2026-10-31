//! Phase 26.3 — virtio-blk driver DDENV consumption pins.
//!
//! `crates/virtio-blk-driver` is a `no_std` binary — the host suite can
//! only pin its source contract plus the shared-schema fields it
//! consumes. The ratified 26.3 behavior:
//!
//! * initial-RDI capture: a `global_asm!` `_start` prologue stores the
//!   raw entry register into `ENTRY_RDI` before any Rust runs (the
//!   tcg_driver 24.8c pattern — the captured value is the seeded
//!   register image, not an ABI-inferred argument);
//! * both-doors corroboration: `ENTRY_RDI == SYS_THREAD_ARG0 ==
//!   DDENV_MAP_VADDR` verdict (`VBLK_RDI_MATCH`/`VBLK_RDI_MISMATCH`,
//!   mismatch is a loud spawn-contract breach);
//! * DDENV resolution: the entry matching the 26.2 spec's identity
//!   tuple (ns=PCI_BDF, record_id `0x1800`, class GENERIC, tag `0x30`,
//!   EXCLUSIVE) supplies `handle_slot`/`dma_authority_slot` — the
//!   hardcoded `CHILD_CSPACE_VIRTIO_DEVICE_SLOT`=320 survives only on
//!   the legacy fallback arms (`VBLK_LEGACY_MODE` on RDI==0 or a DDENV
//!   block that does not resolve);
//! * DQ-26-4 evidence leg: `SYS_DMA_DOMAIN_CREATE` on the
//!   claim-delivered `Authority(DEVICE_DMA)`; `SYS_DMA_ATTACH` is
//!   §5.1-IR-gated and unreachable under TCG — never attempted, the
//!   `VBLK_ATTACH_GATED` marker records the boundary.

#[cfg(test)]
mod tests {
    use crate::ddenv::{DDENV_SLOT_NONE, Ddenv, DdenvDevice};
    use crate::source_pins::read_anchor;

    const VBLK_MAIN: &str = "crates/virtio-blk-driver/src/main.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start_marker..end_marker)` — panics when absent.
    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    // ── Entry-RDI capture ────────────────────────────────────────────

    /// The `_start` prologue stores the raw `rdi` into `ENTRY_RDI` as
    /// its first instruction and jumps to `rust_entry` — nothing may
    /// precede the store, and no Rust `extern "C" fn _start` may remain
    /// to shadow the symbol.
    #[test]
    fn entry_rdi_prologue_source_pin() {
        let src = read_anchor(VBLK_MAIN);
        let f = flat(&src);
        assert!(
            f.contains("staticmutENTRY_RDI:u64=0"),
            "the ENTRY_RDI capture static must exist"
        );
        assert!(
            f.contains("\"_start:\"") && f.contains("movqwordptr[rip+{slot}],rdi"),
            "the prologue must store rdi before any Rust code runs"
        );
        assert!(
            f.contains("slot=symENTRY_RDI") && f.contains("entry=symrust_entry"),
            "the store must target ENTRY_RDI and jump to rust_entry"
        );
        assert!(
            !f.contains("fn_start("),
            "a Rust _start would shadow the asm entry symbol"
        );
        // The store precedes the entry call inside the prologue
        // text. Re-aim (userland-rt-r1): `call {entry}` — the call's
        // push delivers the ≡8 SysV callee alignment (F-AURT-4).
        let store = src.find("mov qword ptr [rip + {slot}], rdi").unwrap();
        let jump = src.find("call {entry}").unwrap();
        assert!(store < jump, "the rdi store must precede the entry call");
    }

    // ── Both-doors corroboration ─────────────────────────────────────

    /// The verdict compares all three contract quantities and emits the
    /// parseable markers; the DDENV block is read through the
    /// rdi-delivered address (the entry-register door), never through
    /// `thread_arg0` alone.
    #[test]
    fn rdi_door_corroboration_source_pin() {
        let src = read_anchor(VBLK_MAIN);
        let f = flat(&src);
        assert!(
            f.contains("letentry_rdi=unsafe{ENTRY_RDI};"),
            "rust_entry must read the captured register image"
        );
        assert!(
            f.contains("letarg0=thread_arg0();"),
            "the SYS_THREAD_ARG0 read-back door must be consulted"
        );
        for token in ["VBLK_RDI_MATCH", "VBLK_RDI_MISMATCH", "DDENV_MAP_VADDR"] {
            assert!(f.contains(token), "missing verdict surface: {token}");
        }
        assert!(
            f.contains("corroborate_ddenv(entry_rdi)"),
            "DDENV must be parsed through the rdi-delivered address"
        );
        // Mismatch is a contract breach — a terminal verdict, not a
        // fallback path.
        let mm = src.find("VBLK_RDI_MISMATCH").unwrap();
        let after = &src[mm..];
        assert!(
            after.find("fail_and_park").unwrap() < after.find("VBLK_RDI_MATCH").unwrap_or(usize::MAX),
            "the mismatch arm must reach fail_and_park"
        );
    }

    // ── DDENV resolution + slot consumption ──────────────────────────

    /// `corroborate_ddenv` validates the header and resolves our own
    /// entry by the exact identity tuple init's 26.2 spec declares —
    /// the constants must match the spec block verbatim.
    #[test]
    fn ddenv_resolution_matches_spec_identity() {
        let src = read_anchor(VBLK_MAIN);
        let f = flat(&src);
        let body = flat(&between(&src, "fn corroborate_ddenv(", "fn dma_evidence_leg("));
        assert!(
            body.contains("ddenv.magic!=DDENV_MAGIC") && body.contains("ddenv.version!=DDENV_VERSION"),
            "the header check is the fail-closed gate"
        );
        for token in [
            "d.namespace==CLAIM_NS",
            "d.device_id==CLAIM_RECORD_ID",
            "d.class==DDENV_CLASS_GENERIC",
            "d.class_tag==CLAIM_CLASS_TAG",
            "d.access==CLAIM_ACCESS_EXCLUSIVEasu8",
        ] {
            assert!(body.contains(token), "entry resolve missing {token}");
        }
        assert!(
            body.contains("dev.handle_slot") && body.contains("dev.dma_authority_slot"),
            "the corroborated entry must supply both installed slots"
        );

        // The crate's declared identity is the spec's — same tuple.
        for token in [
            "CLAIM_NS:u8=DEVICE_NS_PCI_BDFasu8",
            "CLAIM_RECORD_ID:u64=0x1800",
            "CLAIM_CLASS_TAG:u16=0x30",
        ] {
            assert!(f.contains(token), "crate identity drifted: {token}");
        }
        let spec = flat(&read_anchor(INIT_LOADER));
        let spec_idx = spec.find("elf_name:\"virtio_blk_driver.elf\"").unwrap();
        let spec_block = &spec[spec_idx..(spec_idx + 1200).min(spec.len())];
        for token in [
            "namespace:DEVICE_NS_PCI_BDFasu8",
            "record_id:0x1800",
            "class:DDENV_CLASS_GENERIC",
            "class_tag:0x30",
            "access:CLAIM_ACCESS_EXCLUSIVEasu8",
        ] {
            assert!(
                spec_block.contains(token),
                "spec no longer declares {token} — update the crate identity"
            );
        }
    }

    /// `cap_cptr` is sourced from the doors: the DDENV `handle_slot` on
    /// the corroborated arm, `CHILD_CSPACE_VIRTIO_DEVICE_SLOT` only on
    /// the no-RDI legacy arm — and the `SYS_VIRTIO_*` sequence downstream
    /// is untouched (`VirtioBlkDriver::new(cap_cptr, window)`).
    #[test]
    fn cap_source_selection_source_pin() {
        let src = read_anchor(VBLK_MAIN);
        let f = flat(&src);
        assert!(
            f.contains("dev.handle_slot"),
            "the DDENV handle_slot must be the domain-mode cap source"
        );
        // The broker slot may appear only on the no-RDI fallback arm
        // inside rust_entry — never inside corroborate_ddenv or the DMA
        // leg. An unresolved DDENV under a matching door pair is a
        // spawn-contract breach and must terminate, not run the empty
        // legacy slot (26-rev minor-1).
        let entry = flat(&between(&src, "fn rust_entry(", "mod d3b"));
        let arms: Vec<&str> = f.matches("VBLK_LEGACY_MODE").collect();
        assert_eq!(arms.len(), 1, "exactly one legacy-mode arm exists (no-rdi)");
        assert_eq!(
            entry.matches("CHILD_CSPACE_VIRTIO_DEVICE_SLOT").count(),
            1,
            "the legacy slot constant must appear only on the no-rdi arm"
        );
        assert!(f.contains("VBLK_LEGACY_MODEreason=no-rdi"), "missing no-rdi arm");
        assert!(
            f.contains("FAILreason=ddenv-unresolved"),
            "unresolved DDENV under MATCH must fail, not fall back"
        );
        assert!(
            entry.contains("VirtioBlkDriver::new(cap_cptr,window)"),
            "the driver must run on the door-selected cap_cptr"
        );
    }

    // ── DQ-26-4 evidence leg ─────────────────────────────────────────

    /// CREATE evidence on the claim-delivered authority; ATTACH stays
    /// unreachable — the verb must not appear in the crate at all, and
    /// the gated marker emits unconditionally after the CREATE attempt.
    #[test]
    fn dma_evidence_leg_source_pin() {
        let src = read_anchor(VBLK_MAIN);
        let f = flat(&src);
        let leg = flat(&between(&src, "fn dma_evidence_leg(", "extern \"C\" fn rust_entry("));
        assert!(
            leg.contains("dma_domain_create(dev.dma_authority_slot"),
            "CREATE must consume the DDENV dma_authority_slot"
        );
        assert!(leg.contains("VBLK_DMA_DOMAIN_CREATED"), "CREATE-success marker missing");
        assert!(
            leg.contains("VBLK_DMA_DOMAIN_CREATE_FAILED"),
            "CREATE-failure marker missing"
        );
        assert!(leg.contains("VBLK_ATTACH_GATED"), "gated-boundary marker missing");
        assert!(
            !f.contains("dma_attach_device") && !f.contains("dma_detach_device"),
            "SYS_DMA_ATTACH is §5.1-IR-gated under TCG — its wrapper must never be called"
        );
        // Marker order inside the leg: CREATE precedes the gated marker.
        let created = leg.find("VBLK_DMA_DOMAIN_CREATED").unwrap();
        let gated = leg.find("VBLK_ATTACH_GATED").unwrap();
        assert!(created < gated, "CREATE evidence precedes the gated marker");
    }

    /// The DDENV consumption precedes the unchanged virtio probe —
    /// markers emit before `virtio_get_status` runs the device check.
    #[test]
    fn evidence_precedes_protocol_source_pin() {
        let src = read_anchor(VBLK_MAIN);
        let entry = between(&src, "fn rust_entry(", "mod d3b");
        let match_idx = entry.find("VBLK_RDI_MATCH").unwrap();
        let ddenv_idx = entry.find("corroborate_ddenv(entry_rdi)").unwrap();
        let leg_idx = entry.find("dma_evidence_leg(&dev)").unwrap();
        let probe_idx = entry.find("virtio_get_status(cap_cptr)").unwrap();
        assert!(
            match_idx < ddenv_idx && ddenv_idx < leg_idx && leg_idx < probe_idx,
            "order: door verdict → DDENV resolve → DMA leg → device probe"
        );
    }

    // ── Shared-schema asserts ────────────────────────────────────────

    /// The fields the driver consumes exist on the frozen DDENV layout:
    /// `handle_slot`/`dma_authority_slot` are u16 with `DDENV_SLOT_NONE`
    /// as the not-installed sentinel.
    #[test]
    fn ddenv_schema_fields_pin() {
        let env = Ddenv::new();
        let dev = env.devices[0];
        assert_eq!(dev.handle_slot, DDENV_SLOT_NONE);
        assert_eq!(dev.dma_authority_slot, DDENV_SLOT_NONE);
        assert_eq!(core::mem::size_of::<DdenvDevice>(), 136);
        assert_eq!(core::mem::size_of::<Ddenv>(), 1632); // Re-aim (spawn-runv): +528B args block
    }
}
