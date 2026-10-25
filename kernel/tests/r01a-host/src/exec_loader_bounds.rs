//! LANE-11 (exec-loader) — unified canonical user-half bound.
//!
//! The exclusive bound on every user-space map/load path is now
//! `USER_CANONICAL_TOP + 1` (`0x0000_8000_0000_0000`), single-sourced in
//! `kernel/src/mm/user_range.rs`. The kernel `load_elf` previously used
//! `0x8000_0000_0000_0000`, which admitted the non-canonical gap
//! (`0x0000_8000_0000_0000`..`0x0000_7FFF_FFFF_FFFF` is canonical;
//! `0x0000_8000_0000_0000`..`0xFFFF_7FFF_FFFF_FFFF` is not) — a PT_LOAD
//! landing there would alias into the shared kernel-half PML4 slots.
//!
//! Kernel page-table internals cannot run on host, so — same convention
//! as `mm_map_anon_atomic.rs` — these tests mirror the `load_elf`
//! validation contract (`validate_pt_load` + the entry gate) and pin
//! the production wiring by source. The init-side planner is exercised
//! directly in `init/tests/exec-loader-host` (`elfplan` by `#[path]`).
//! Software-model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    /// Mirror of `kernel/src/loader/elf.rs::USER_SPACE_LIMIT` — derived
    /// from the mounted production constant, not a copy.
    const USER_SPACE_LIMIT: u64 = crate::user_range::USER_CANONICAL_TOP + 1;
    const PAGE_SIZE: u64 = 4096;

    /// Mirror of `kernel/src/loader/elf.rs::validate_pt_load`: identical
    /// check order and reject set —
    ///   `p_offset + p_filesz <= elf_len` (checked add),
    ///   `p_filesz <= p_memsz`,
    ///   `p_vaddr != 0` (null page) and `< USER_SPACE_LIMIT`,
    ///   `p_vaddr + p_memsz` checked, `<= USER_SPACE_LIMIT`.
    /// Returns the exclusive segment end, like production.
    fn kernel_validate_pt_load(
        p_offset: u64,
        p_vaddr: u64,
        p_filesz: u64,
        p_memsz: u64,
        elf_len: usize,
    ) -> Result<u64, &'static str> {
        let seg_end_file = p_offset
            .checked_add(p_filesz)
            .ok_or("file range overflow")?;
        if seg_end_file as usize > elf_len {
            return Err("PT_LOAD file range out of bounds");
        }
        if p_filesz > p_memsz {
            return Err("PT_LOAD filesz exceeds memsz");
        }
        if p_vaddr == 0 || p_vaddr >= USER_SPACE_LIMIT {
            return Err("PT_LOAD vaddr outside canonical user range");
        }
        let end_vaddr = p_vaddr.checked_add(p_memsz).ok_or("segment end wrap")?;
        if end_vaddr > USER_SPACE_LIMIT {
            return Err("PT_LOAD segment crosses canonical user bound");
        }
        Ok(end_vaddr)
    }

    /// Mirror of the `load_elf` entry gate (validated before any mapping):
    /// `e_entry != 0 && e_entry < USER_SPACE_LIMIT`.
    fn kernel_validate_entry(e_entry: u64) -> Result<(), &'static str> {
        if e_entry == 0 || e_entry >= USER_SPACE_LIMIT {
            return Err("entry point outside canonical user range");
        }
        Ok(())
    }

    const ELF_LEN: usize = 0x10000;

    /// top-1 page: a segment ending exactly at the exclusive bound is
    /// inside the canonical user half and must load.
    #[test]
    fn segment_ending_at_bound_is_accepted() {
        let end = kernel_validate_pt_load(
            0x1000,
            USER_SPACE_LIMIT - PAGE_SIZE,
            0x100,
            PAGE_SIZE,
            ELF_LEN,
        )
        .expect("last canonical page must be loadable");
        assert_eq!(end, USER_SPACE_LIMIT);
        // Unaligned start, end still at the bound — also legal.
        kernel_validate_pt_load(0x1000, USER_SPACE_LIMIT - 0x1234, 0x100, 0x1234, ELF_LEN)
            .expect("unaligned segment ending at bound must be loadable");
    }

    /// The first non-canonical page — and the whole gap the old
    /// `0x8000_0000_0000_0000` bound admitted — must reject.
    #[test]
    fn segment_at_or_above_bound_is_rejected() {
        for vaddr in [
            USER_SPACE_LIMIT,      // first non-canonical page
            0x0000_9000_0000_0000, // non-canonical gap
            0x8000_0000_0000_0000, // old (wrong) bound
            0xFFFF_8000_0000_0000, // kernel half
        ] {
            assert_eq!(
                kernel_validate_pt_load(0x1000, vaddr, 0x100, 0x1000, ELF_LEN),
                Err("PT_LOAD vaddr outside canonical user range"),
                "vaddr {vaddr:#x} must reject"
            );
        }
        // Starts inside, crosses the bound by one byte.
        assert_eq!(
            kernel_validate_pt_load(0x1000, USER_SPACE_LIMIT - 0x800, 0x80, 0x801, ELF_LEN),
            Err("PT_LOAD segment crosses canonical user bound")
        );
    }

    /// `p_vaddr + p_memsz` wrap-around: checked_add must reject, not wrap
    /// to a low (in-range-looking) end.
    #[test]
    fn segment_end_wraparound_is_rejected() {
        assert_eq!(
            kernel_validate_pt_load(0x1000, 0x400000, 0x100, u64::MAX, ELF_LEN),
            Err("segment end wrap")
        );
        // Wrap to exactly page 0 — a classic smuggle — still rejects.
        assert_eq!(
            kernel_validate_pt_load(0x1000, 0x1000, 0x100, u64::MAX - 0x1000 + 1, ELF_LEN),
            Err("segment end wrap")
        );
        // And the file-range arithmetic wraps the same way.
        assert_eq!(
            kernel_validate_pt_load(u64::MAX - 7, 0x400000, 0x100, 0x100, ELF_LEN),
            Err("file range overflow")
        );
    }

    /// Null-page protection in the loader: `p_vaddr == 0` rejects just
    /// like `SYS_VSPACE_MAP_FRAME`'s `vaddr == 0` rule.
    #[test]
    fn null_segment_vaddr_is_rejected() {
        assert_eq!(
            kernel_validate_pt_load(0x1000, 0, 0x100, 0x1000, ELF_LEN),
            Err("PT_LOAD vaddr outside canonical user range")
        );
    }

    /// Malformed file geometry: filesz exceeding memsz, and file ranges
    /// past the end of the image, reject before any mapping.
    #[test]
    fn malformed_file_geometry_is_rejected() {
        assert_eq!(
            kernel_validate_pt_load(0x1000, 0x400000, 0x800, 0x100, ELF_LEN),
            Err("PT_LOAD filesz exceeds memsz")
        );
        assert_eq!(
            kernel_validate_pt_load(0x1000, 0x400000, ELF_LEN as u64, ELF_LEN as u64, 0x1400),
            Err("PT_LOAD file range out of bounds")
        );
    }

    /// Entry point must be non-zero and below the bound: the old limit
    /// admitted the non-canonical gap as an entry RIP.
    #[test]
    fn entry_boundaries_around_canonical_top() {
        assert!(kernel_validate_entry(0).is_err(), "null entry");
        assert!(
            kernel_validate_entry(USER_SPACE_LIMIT - 1).is_ok(),
            "last canonical byte"
        );
        for entry in [
            USER_SPACE_LIMIT,
            0x0000_9000_0000_0000,
            0xFFFF_8000_0000_0000,
            u64::MAX,
        ] {
            assert!(
                kernel_validate_entry(entry).is_err(),
                "entry {entry:#x} must reject"
            );
        }
    }

    /// Source gate for the production unification — the mirror above
    /// cannot drift:
    ///
    /// * `USER_SPACE_LIMIT` in `load_elf` derives from
    ///   `USER_CANONICAL_TOP + 1` — no standalone `0x8000…` bound.
    /// * Every PT_LOAD runs `validate_pt_load` in a pre-pass BEFORE
    ///   `PageTableManager::new_for_process` (reject-before-map, the
    ///   elfplan ordering) and again inside the map loop.
    /// * The phdr gate keeps `p_filesz <= p_memsz`, checked file range,
    ///   null-vaddr rejection and checked `p_memsz` end.
    /// * Entry gate rejects `e_entry == 0` before the segment loop.
    /// * Header parity with elfplan: `e_ident[4]`/`e_ident[5]` checked.
    /// * `abi::USER_CANONICAL_TOP` aliases `mm::user_range` — one
    ///   definition for syscall and loader bounds.
    ///
    /// Mutation criterion: restore the old literal bound, drop the
    /// filesz/null-vaddr/entry checks, or move validation back after the
    /// map loop — these assertions fail while the model tests still pass.
    #[test]
    fn kernel_loader_bound_pinned_by_source() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/loader/elf.rs"
        ))
        .expect("read loader/elf.rs")
        .replace("\r\n", "\n");

        // Single canonical derivation — no standalone literal bound.
        assert!(
            src.contains("USER_SPACE_LIMIT: u64 = USER_CANONICAL_TOP + 1"),
            "USER_SPACE_LIMIT must derive from USER_CANONICAL_TOP"
        );
        let const_line = src
            .lines()
            .filter(|l| l.contains("const USER_SPACE_LIMIT"))
            .count();
        assert_eq!(const_line, 1, "exactly one bound constant");

        // The segment gate keeps the full parity check set.
        for needle in [
            "phdr.p_filesz > phdr.p_memsz",
            "phdr.p_vaddr == 0 || phdr.p_vaddr >= USER_SPACE_LIMIT",
            "phdr.p_vaddr.checked_add(phdr.p_memsz)",
            "end_vaddr > USER_SPACE_LIMIT",
        ] {
            assert!(src.contains(needle), "missing segment check: {needle}");
        }

        // Reject-before-map: a `for i in 0..phdr_num` loop calling
        // validate_pt_load must precede the first PageTableManager use.
        let pre_loop = src.find("for i in 0..phdr_num").expect("validation pass");
        let vspace = src
            .find("PageTableManager::new_for_process")
            .expect("vspace creation");
        assert!(
            pre_loop < vspace,
            "all PT_LOADs must validate before the mapping pass"
        );
        assert!(
            src.matches("validate_pt_load(&phdr").count() >= 2,
            "pre-pass and map loop must both run the segment gate"
        );

        // tools/fuzz `kernel_elf` findings, pinned: the null-page rule
        // holds per PAGE (vaddr 1..4095 rounds down to page 0), and a
        // PF_W|PF_X segment refuses in the gate instead of reaching
        // map_page_no_flush's W^X panic. Both live inside
        // validate_pt_load, so the pre-pass rejects before any map;
        // the pre-pass also bounds the summed page visits.
        for needle in [
            "phdr.p_vaddr & !(PAGE_SIZE as u64 - 1) == 0",
            "(phdr.p_flags & PF_W) != 0 && (phdr.p_flags & PF_X) != 0",
            // Pre-pass bound on summed PT_LOAD page visits (overlap DoS).
            "page_visits > MAX_PAGE_VISITS",
        ] {
            assert!(src.contains(needle), "missing segment check: {needle}");
        }

        // Entry gate up front: `e_entry == 0` check precedes the map loop.
        let entry_gate = src.find("header.e_entry == 0").expect("entry gate");
        assert!(entry_gate < vspace, "entry must validate before mapping");

        // Header parity with elfplan: class + endianness checked.
        assert!(src.contains("e_ident[4]") && src.contains("e_ident[5]"));

        // abi.rs: the syscall-side constant aliases the mm definition —
        // one source of truth for the bound.
        let abi = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/abi.rs"
        ))
        .expect("read syscall/abi.rs")
        .replace("\r\n", "\n");
        assert!(
            abi.contains("USER_CANONICAL_TOP: u64 = crate::mm::user_range::USER_CANONICAL_TOP"),
            "abi::USER_CANONICAL_TOP must alias mm::user_range"
        );
    }
}
