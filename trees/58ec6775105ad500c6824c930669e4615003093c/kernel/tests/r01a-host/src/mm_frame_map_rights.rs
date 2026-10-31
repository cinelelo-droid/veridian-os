//! LANE-09 (memory-mm) — `SYS_VSPACE_MAP_FRAME` EXECUTE-rights bypass.
//!
//! Defect: the `SYS_VSPACE_MAP_FRAME` arm decoded `map_flags` inline and
//! honored `FRAME_MAP_EXEC` by clearing `NO_EXECUTE` without ever
//! consulting the frame capability's `EXECUTE` right
//! (`kernel/src/syscall/mod.rs`, pre-fix ~line 2328). `SYS_FRAME_MAP` and
//! `SYS_FRAME_PROTECT` route the identical decision through
//! `decode_frame_page_flags` (`kernel/src/syscall/helpers.rs`), which
//! refuses `FRAME_MAP_EXEC` when the cap lacks `CapRights::EXECUTE` and
//! refuses any readable mapping when it lacks `READ`.
//!
//! Impact: `SYS_CNODE_MINT` lets a holder mint a rights-reduced Frame cap
//! (e.g. `READ|WRITE` — data-only sharing). The holder of that reduced
//! cap could still obtain an *executable* user PTE for the frame via
//! `SYS_VSPACE_MAP_FRAME` — and, holding `WRITE`, a second writable
//! mapping of the same frame: W^X and the rights model both defeated.
//!
//! Fix: the arm now decodes through the shared
//! `decode_frame_page_flags(&frame_cap, map_flags)`; the `WRITE`-right
//! lookup gate and the MMIO cache-flag adjustment are unchanged.
//!
//! The syscall dispatch body is not compiled on host. These tests pin
//! (a) the rights matrix using the real `Capability`/`CapRights` types
//! and (b) the production wiring by source, so the mirror cannot drift.
//! Software-model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::syscall::abi::{FRAME_MAP_EXEC, FRAME_MAP_WC, FRAME_MAP_WRITE};

    /// Mirror of `decode_frame_page_flags`
    /// (`kernel/src/syscall/helpers.rs`): the cap-rights decision every
    /// frame-map path must make. Returns whether the resulting PTE is
    /// executable; `Err` means the syscall refuses before touching the
    /// page tables.
    ///
    /// Mutation criterion: drop the `wants_exec → EXECUTE` arm and the
    /// rights-reduced cases below return `Ok(true)` instead of `Err`.
    fn model_pte_is_executable(
        cap: &Capability,
        map_flags: u64,
    ) -> Result<bool, &'static str> {
        if (map_flags & !(FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC)) != 0 {
            return Err("invalid frame map flags");
        }
        if !cap.has_right(CapRights::READ) {
            return Err("frame capability missing READ right");
        }
        let wants_write = (map_flags & FRAME_MAP_WRITE) != 0;
        let wants_exec = (map_flags & FRAME_MAP_EXEC) != 0;
        if wants_write && wants_exec {
            return Err("W^X policy forbids WRITE+EXEC mappings");
        }
        if wants_write && !cap.has_right(CapRights::WRITE) {
            return Err("frame capability missing WRITE right");
        }
        if wants_exec && !cap.has_right(CapRights::EXECUTE) {
            return Err("frame capability missing EXECUTE right");
        }
        Ok(wants_exec)
    }

    fn frame_cap(rights: CapRights) -> Capability {
        Capability::for_object(
            CapType::Frame,
            rights,
            ObjectHandle {
                id: 7,
                generation: 1,
            },
        )
    }

    /// The exploit shape: a `READ|WRITE` frame cap minted by
    /// `SYS_CNODE_MINT` deliberately withholds `EXECUTE` — data sharing
    /// without code authority. Through the old inline decoder,
    /// `SYS_VSPACE_MAP_FRAME(cap, vs, va, FRAME_MAP_EXEC)` still produced
    /// an executable PTE. The shared decoder must refuse.
    #[test]
    fn rights_reduced_frame_cap_cannot_mint_executable_mapping() {
        // The minted data-only cap: R|W, no EXECUTE, no GRANT, no REVOKE.
        let reduced = frame_cap(CapRights::READ | CapRights::WRITE);
        assert!(!reduced.has_right(CapRights::EXECUTE));
        assert_eq!(
            model_pte_is_executable(&reduced, FRAME_MAP_EXEC),
            Err("frame capability missing EXECUTE right"),
            "R|W cap + FRAME_MAP_EXEC must be refused"
        );

        // WRITE without READ must not mint even a readable mapping: the
        // PTE is architecturally read-capable, so READ is required for
        // any map (the SYS_FRAME_MAP contract).
        let write_only = frame_cap(CapRights::WRITE);
        assert_eq!(
            model_pte_is_executable(&write_only, FRAME_MAP_WRITE),
            Err("frame capability missing READ right"),
            "W-only cap must not create a readable mapping"
        );

        // W^X stands even for a full-rights cap.
        let full = frame_cap(CapRights::ALL);
        assert_eq!(
            model_pte_is_executable(&full, FRAME_MAP_WRITE | FRAME_MAP_EXEC),
            Err("W^X policy forbids WRITE+EXEC mappings")
        );

        // Sanity: the legitimate shape still passes — an ALL-rights cap
        // (what retype produces for Frame: family mask = ALL) may map X.
        assert_eq!(model_pte_is_executable(&full, FRAME_MAP_EXEC), Ok(true));
        assert_eq!(model_pte_is_executable(&full, FRAME_MAP_WRITE), Ok(false));
        assert_eq!(model_pte_is_executable(&full, 0), Ok(false));
    }

    /// Unknown flag bits must be refused before any rights decision —
    /// FRAME_MAP_KNOWN_BITS is `WRITE|EXEC|WC`.
    #[test]
    fn unknown_map_flag_bits_are_refused() {
        let full = frame_cap(CapRights::ALL);
        assert_eq!(
            model_pte_is_executable(&full, 1 << 3),
            Err("invalid frame map flags")
        );
        // WC is a known bit: accepted by the decoder (applied later by
        // the handler's MMIO branch), still not executable.
        assert_eq!(model_pte_is_executable(&full, FRAME_MAP_WC), Ok(false));
    }

    /// Source gate: the production `SYS_VSPACE_MAP_FRAME` arm must decode
    /// `map_flags` through `decode_frame_page_flags(&frame_cap, …)` — the
    /// only rights-aware decoder — and must never re-interpret
    /// `FRAME_MAP_EXEC` itself (that was the bypass). The decoder must
    /// keep its `wants_exec → EXECUTE` right gate.
    ///
    /// Mutation criterion: reintroduce an inline `FRAME_MAP_EXEC → clear
    /// NO_EXECUTE` decode (or drop the decoder call) and the assertions
    /// fail even though the model tests still pass.
    #[test]
    fn vspace_map_frame_production_wiring_is_pinned_by_source() {
        let mod_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/mod.rs"
        ))
        .expect("read syscall/mod.rs");
        let arm_start = mod_src
            .find("SYS_VSPACE_MAP_FRAME =>")
            .expect("SYS_VSPACE_MAP_FRAME arm");
        let arm_end = mod_src[arm_start..]
            .find("SYS_IOPORT_ENABLE =>")
            .map(|i| arm_start + i)
            .expect("next syscall arm");
        let arm = &mod_src[arm_start..arm_end];

        let decode = arm
            .find("decode_frame_page_flags(&frame_cap")
            .expect("the arm must decode through the shared rights gate");
        let map = arm.find("vmm.map_page").expect("map_page call");
        assert!(
            decode < map,
            "rights decoding must precede the page-table edit"
        );
        // The arm may *mention* FRAME_MAP_EXEC in comments, but it must
        // never re-interpret the bit: the old inline decode tested
        // `(map_flags & FRAME_MAP_EXEC)` to clear NO_EXECUTE — that code
        // shape is the bypass.
        assert!(
            !arm.contains("(map_flags & FRAME_MAP_EXEC)"),
            "the exec-intent decision belongs to the decoder alone — the \
             arm must not test FRAME_MAP_EXEC itself"
        );

        let helpers_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/helpers.rs"
        ))
        .expect("read syscall/helpers.rs");
        let dec = helpers_src
            .find("fn decode_frame_page_flags")
            .expect("decode_frame_page_flags");
        let window = &helpers_src[dec..(dec + 2500).min(helpers_src.len())];
        assert!(
            window.contains("wants_exec && !cap.has_right(CapRights::EXECUTE)"),
            "decode_frame_page_flags must refuse exec mappings without the \
             EXECUTE right"
        );
        assert!(
            window.contains("!cap.has_right(CapRights::READ)"),
            "decode_frame_page_flags must require READ for any readable \
             mapping"
        );
    }
}
