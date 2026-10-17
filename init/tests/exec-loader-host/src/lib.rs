//! Host tests for the init loader's validated ELF64 `PT_LOAD` planner
//! (`init/src/elfplan.rs`), included by `#[path]` — the same code that
//! `spawn_agent`/`spawn_virtio_driver` run at ring 3 during boot.

#[path = "../../../src/elfplan.rs"]
pub mod elfplan;

#[path = "../../../src/dynrows.rs"]
pub mod dynrows;

#[cfg(test)]
mod tests {
    use super::elfplan::*;

    /// Init-side exclusive user-space bound (one past USER_CANONICAL_TOP).
    const USER_LIMIT: u64 = 0x0000_8000_0000_0000;

    #[derive(Clone, Copy)]
    struct Seg {
        p_type: u32,
        flags: u32,
        offset: u64,
        vaddr: u64,
        filesz: u64,
        memsz: u64,
    }

    const LOAD: u32 = 1;

    fn seg(flags: u32, offset: u64, vaddr: u64, filesz: u64, memsz: u64) -> Seg {
        Seg {
            p_type: LOAD,
            flags,
            offset,
            vaddr,
            filesz,
            memsz,
        }
    }

    /// Build a synthetic ELF64 image: 64-byte header, program headers at
    /// `phoff`, then `tail` bytes of payload padding.
    fn make_elf(segs: &[Seg], entry: u64, tail: usize) -> Vec<u8> {
        make_elf_with(segs, entry, tail, 64, 56)
    }

    fn make_elf_with(
        segs: &[Seg],
        entry: u64,
        tail: usize,
        phoff: u64,
        phentsize: u16,
    ) -> Vec<u8> {
        let table_len = segs.len() * phentsize as usize;
        let mut v = vec![0u8; phoff as usize + table_len + tail];
        v[0] = 0x7F;
        v[1] = b'E';
        v[2] = b'L';
        v[3] = b'F';
        v[4] = 2; // ELFCLASS64
        v[5] = 1; // little-endian
        v[6] = 1; // EI_VERSION
        v[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
        v[18..20].copy_from_slice(&0x3Eu16.to_le_bytes()); // EM_X86_64
        v[24..32].copy_from_slice(&entry.to_le_bytes());
        v[32..40].copy_from_slice(&phoff.to_le_bytes());
        v[52..54].copy_from_slice(&64u16.to_le_bytes()); // e_ehsize
        v[54..56].copy_from_slice(&phentsize.to_le_bytes());
        v[56..58].copy_from_slice(&(segs.len() as u16).to_le_bytes()); // e_phnum
        for (i, s) in segs.iter().enumerate() {
            let b = phoff as usize + i * phentsize as usize;
            v[b..b + 4].copy_from_slice(&s.p_type.to_le_bytes());
            v[b + 4..b + 8].copy_from_slice(&s.flags.to_le_bytes());
            v[b + 8..b + 16].copy_from_slice(&s.offset.to_le_bytes());
            v[b + 16..b + 24].copy_from_slice(&s.vaddr.to_le_bytes());
            v[b + 32..b + 40].copy_from_slice(&s.filesz.to_le_bytes());
            v[b + 40..b + 48].copy_from_slice(&s.memsz.to_le_bytes());
            v[b + 48..b + 56].copy_from_slice(&4096u64.to_le_bytes());
        }
        v
    }

    /// Mirror of the agent.ld layout: R+X text, R-only rodata, RW data
    /// (filesz < memsz for .bss), all page-congruent, entry = _start.
    fn agent_like_elf() -> Vec<u8> {
        make_elf(
            &[
                seg(PF_X | 4, 0x1000, 0x400000, 0x1800, 0x1800), // text
                seg(4, 0x2800, 0x402000, 0x400, 0x400),          // rodata
                seg(PF_W | 4, 0x2C00, 0x403000, 0x40, 0x200),    // data + bss
            ],
            0x400000,
            0x4000, // payload after the phdr table
        )
    }

    #[test]
    fn parses_agent_layout() {
        let elf = agent_like_elf();
        let image = ElfImage::parse(&elf, USER_LIMIT).expect("valid ELF rejected");
        assert_eq!(image.entry(), 0x400000);
        let segs: Vec<LoadSegment> = image.load_segments().collect();
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0].flags & PF_X, PF_X);
        assert_eq!(segs[0].flags & PF_W, 0);
        assert_eq!(segs[2].flags & PF_W, PF_W);
        assert_eq!(segs[0].page_count(), 2);
        assert_eq!(segs[2].page_count(), 1); // memsz 0x200 fits one page
    }

    #[test]
    fn file_range_intersects_pages_correctly() {
        let elf = agent_like_elf();
        let image = ElfImage::parse(&elf, USER_LIMIT).unwrap();
        let segs: Vec<LoadSegment> = image.load_segments().collect();
        let text = segs[0];
        // First page: whole page backed by file.
        assert_eq!(
            text.file_range_for_page(0x400000),
            Some((0x1000, 0x1000, 0))
        );
        // Second page: filesz remainder 0x800.
        assert_eq!(
            text.file_range_for_page(0x401000),
            Some((0x2000, 0x800, 0))
        );
        // Beyond filesz (past memsz end): nothing — but page outside the
        // segment's page range isn't queried by the loader; a page beyond
        // file coverage returns None.
        let data = segs[2];
        assert_eq!(data.file_range_for_page(0x403000), Some((0x2C00, 0x40, 0)));
    }

    #[test]
    fn bss_tail_yields_no_file_range() {
        // Segment whose second page is entirely .bss (filesz ends inside
        // page 0): the bss page must map zero-filled, no copy.
        let elf = make_elf(
            &[seg(PF_W | 4, 0x1000, 0x400000, 0x800, 0x1800)],
            0x400000,
            0x2000,
        );
        let image = ElfImage::parse(&elf, USER_LIMIT).unwrap();
        let segs: Vec<LoadSegment> = image.load_segments().collect();
        assert_eq!(segs[0].page_count(), 2);
        assert_eq!(
            segs[0].file_range_for_page(0x400000),
            Some((0x1000, 0x800, 0))
        );
        assert_eq!(segs[0].file_range_for_page(0x401000), None);
    }

    #[test]
    fn unaligned_vaddr_offsets_copy_into_page() {
        // vaddr 0x400123: first covered page is 0x400000 and the file
        // bytes start at dst offset 0x123.
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, 0x400123, 0x200, 0x200)],
            0x400123,
            0x2000,
        );
        let image = ElfImage::parse(&elf, USER_LIMIT).unwrap();
        let segs: Vec<LoadSegment> = image.load_segments().collect();
        assert_eq!(segs[0].start_page(), 0x400000);
        assert_eq!(segs[0].page_count(), 1);
        assert_eq!(
            segs[0].file_range_for_page(0x400000),
            Some((0x1000, 0x200, 0x123))
        );
    }

    #[test]
    fn noload_segment_maps_zero_pages() {
        // The virtio driver's `.g3_dma` NOLOAD window: filesz == 0.
        let elf = make_elf(
            &[seg(PF_W | 4, 0x2000, 0x4002_0000, 0, 0x8000)],
            0x4002_0000,
            0x2000,
        );
        let image = ElfImage::parse(&elf, USER_LIMIT).unwrap();
        let segs: Vec<LoadSegment> = image.load_segments().collect();
        assert_eq!(segs[0].page_count(), 8);
        for p in 0..8 {
            assert_eq!(segs[0].file_range_for_page(0x4002_0000 + p * 4096), None);
        }
    }

    /// Regression: `spawn_virtio_driver`'s old copy loop indexed the file
    /// at `p_offset + delta` without checking `elf_data.len()` — a phdr
    /// whose file range overruns the image caused an out-of-bounds read.
    #[test]
    fn rejects_segment_file_range_past_end() {
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, 0x400000, 0x9000, 0x9000)],
            0x400000,
            0x100, // image far smaller than the declared file range
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::SegmentFileOutOfBounds)
        );
    }

    #[test]
    fn rejects_file_range_wraparound() {
        let elf = make_elf(
            &[seg(PF_X | 4, u64::MAX - 7, 0x400000, 0x100, 0x100)],
            0x400000,
            0x1000,
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::SegmentAddressOverflow)
        );
    }

    #[test]
    fn rejects_memsz_wraparound() {
        // vaddr below the limit but vaddr + memsz wraps past u64::MAX.
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, 0x7FFF_FFFF_F000, 0x100, u64::MAX)],
            0x400000,
            0x2000,
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::SegmentAddressOverflow)
        );
    }

    #[test]
    fn rejects_segment_in_kernel_space() {
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, 0xFFFF_8000_0000_0000, 0x100, 0x100)],
            0x400000,
            0x2000,
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::SegmentBeyondUserLimit)
        );
        // A segment that starts in-range but extends past the limit
        // (end == limit is legal — exclusive bound; one page over is not).
        let elf2 = make_elf(
            &[seg(PF_X | 4, 0x1000, 0x7FFF_FFFF_0000, 0x100, 0x1_0000_1000)],
            0x400000,
            0x2000,
        );
        assert_eq!(
            ElfImage::parse(&elf2, USER_LIMIT),
            Err(ElfError::SegmentBeyondUserLimit)
        );
    }

    /// Canonical-boundary matrix: the bound is `USER_CANONICAL_TOP + 1`
    /// (exclusive), so the last canonical page is legal and the first
    /// non-canonical page is not. The second case is the unified-limit
    /// regression — the old `0x8000_0000_0000_0000` bound accepted
    /// non-canonical vaddrs like `0x0000_8000_0000_0000`.
    #[test]
    fn segment_boundaries_around_canonical_top() {
        // Top-1 page: [TOP-0xFFF, TOP+1) ends exactly at the limit — OK.
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, USER_LIMIT - 0x1000, 0x80, 0x1000)],
            0x400000,
            0x2000,
        );
        let image = ElfImage::parse(&elf, USER_LIMIT).expect("top-1 page must parse");
        assert_eq!(image.load_segments().count(), 1);

        // First non-canonical page: vaddr == USER_LIMIT — reject.
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, USER_LIMIT, 0x80, 0x1000)],
            0x400000,
            0x2000,
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::SegmentBeyondUserLimit)
        );

        // Non-canonical gap mid-range the old bound admitted.
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, 0x0000_9000_0000_0000, 0x80, 0x1000)],
            0x400000,
            0x2000,
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::SegmentBeyondUserLimit)
        );

        // Starts inside, crosses the boundary by one byte.
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, USER_LIMIT - 0x800, 0x80, 0x801)],
            0x400000,
            0x2000,
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::SegmentBeyondUserLimit)
        );
    }

    /// The null page is unmappable everywhere else (`vaddr == 0` is
    /// rejected by every vspace syscall and the kernel loader); a
    /// PT_LOAD claiming it must fail validation too.
    #[test]
    fn rejects_null_segment_vaddr() {
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, 0, 0x100, 0x1000)],
            0x400000,
            0x2000,
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::SegmentNullVaddr)
        );
        // memsz == 0 segments are skipped before validation — a null
        // vaddr on an empty segment stays harmless.
        let elf = make_elf(&[seg(PF_X | 4, 0x1000, 0, 0x100, 0)], 0x400000, 0x2000);
        ElfImage::parse(&elf, USER_LIMIT).expect("empty null segment is skipped");
    }

    #[test]
    fn rejects_filesz_greater_than_memsz() {
        let elf = make_elf(
            &[seg(PF_W | 4, 0x1000, 0x400000, 0x800, 0x100)],
            0x400000,
            0x2000,
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::FileSzExceedsMemSz)
        );
    }

    #[test]
    fn rejects_bad_headers() {
        assert_eq!(
            ElfImage::parse(&[0u8; 16], USER_LIMIT),
            Err(ElfError::TooSmall)
        );
        let mut elf = agent_like_elf();
        elf[0] = 0x7E;
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::BadMagic)
        );
        let mut elf = agent_like_elf();
        elf[4] = 1; // ELFCLASS32
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::NotClass64)
        );
        let mut elf = agent_like_elf();
        elf[5] = 2; // big-endian
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::NotLittleEndian)
        );
        let mut elf = agent_like_elf();
        elf[18] = 0x28; // AArch64
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::NotX86_64)
        );
    }

    #[test]
    fn rejects_phdr_table_out_of_bounds() {
        // phoff pointing past the image (patched after construction so the
        // buffer stays small).
        let mut elf = make_elf(&[], 0x400000, 0);
        elf[32..40].copy_from_slice(&0xFFFF_0000u64.to_le_bytes());
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::PhdrTableOutOfBounds)
        );
        // One declared phdr but the file ends inside it.
        let mut elf = make_elf(&[seg(PF_X | 4, 0x1000, 0x400000, 0x10, 0x10)], 0x400000, 0x1000);
        elf.truncate(64 + 40);
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::PhdrTableOutOfBounds)
        );
        // phentsize smaller than Elf64_Phdr.
        let elf = make_elf_with(
            &[seg(PF_X | 4, 0x1000, 0x400000, 0x10, 0x10)],
            0x400000,
            0x1000,
            64,
            40,
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::PhdrEntryTooSmall)
        );
    }

    #[test]
    fn rejects_bad_entry_point() {
        let elf = make_elf(&[seg(PF_X | 4, 0x1000, 0x400000, 0x10, 0x10)], 0, 0x2000);
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::BadEntryPoint)
        );
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, 0x400000, 0x10, 0x10)],
            0xFFFF_8000_0000_0000,
            0x2000,
        );
        assert_eq!(
            ElfImage::parse(&elf, USER_LIMIT),
            Err(ElfError::BadEntryPoint)
        );
        // Exactly at the bound and inside the non-canonical gap the old
        // `0x8000_0000_0000_0000` limit admitted — both must reject.
        for entry in [USER_LIMIT, 0x0000_9000_0000_0000] {
            let elf = make_elf(
                &[seg(PF_X | 4, 0x1000, 0x400000, 0x10, 0x10)],
                entry,
                0x2000,
            );
            assert_eq!(
                ElfImage::parse(&elf, USER_LIMIT),
                Err(ElfError::BadEntryPoint),
                "entry {entry:#x} must be rejected"
            );
        }
        // Last canonical byte is inside the user half — accepted.
        let elf = make_elf(
            &[seg(PF_X | 4, 0x1000, 0x400000, 0x10, 0x10)],
            USER_LIMIT - 1,
            0x2000,
        );
        ElfImage::parse(&elf, USER_LIMIT).expect("entry at canonical top is legal");
    }

    #[test]
    fn skips_non_load_and_zero_memsz() {
        let elf = make_elf(
            &[
                Seg {
                    p_type: 4, // PT_NOTE
                    flags: 0,
                    offset: 0,
                    vaddr: 0,
                    filesz: 0,
                    memsz: 0x1000,
                },
                seg(PF_X | 4, 0x1000, 0x400000, 0x100, 0x100),
                seg(PF_W | 4, 0x2000, 0x500000, 0x10, 0), // empty load
            ],
            0x400000,
            0x3000,
        );
        let image = ElfImage::parse(&elf, USER_LIMIT).unwrap();
        let segs: Vec<LoadSegment> = image.load_segments().collect();
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].vaddr, 0x400000);
    }

    #[test]
    fn wide_phentsize_strides_correctly() {
        // e_phentsize > sizeof(Elf64_Phdr) is legal; the walker must use
        // the header-declared stride.
        let elf = make_elf_with(
            &[seg(PF_X | 4, 0x1000, 0x400000, 0x10, 0x10)],
            0x400000,
            0x2000,
            64,
            64,
        );
        let image = ElfImage::parse(&elf, USER_LIMIT).unwrap();
        assert_eq!(image.load_segments().count(), 1);
    }
}

#[cfg(test)]
mod dynrows_tests {
    //! Lane-03 dynamic-row lifecycle: lowest-free reuse after kill,
    //! generation-safe drains, and the tcb_warm rebind flag. This is
    //! the exact state machine `init/src/main.rs` spawn-srv drives.
    use super::dynrows::*;

    #[test]
    fn first_alloc_is_row_zero() {
        let rows = DynRows::new();
        assert_eq!(rows.alloc_row(), Some(0));
        assert_eq!(rows.in_use(), 0);
    }

    #[test]
    fn alloc_prefers_lowest_free_after_kill() {
        // The kill->respawn slot-reuse proof: row 0 goes LIVE, is
        // drained to FREE, and the next alloc must return row 0 again -
        // not a monotonic counter advance.
        let mut rows = DynRows::new();
        let r0 = rows.alloc_row().unwrap();
        rows.mark_live(r0, b"vision_agent");
        let r1 = rows.alloc_row().unwrap();
        rows.mark_live(r1, b"hello");
        assert_eq!((r0, r1), (0, 1));
        assert_eq!(rows.in_use(), 2);

        assert!(rows.begin_drain(r0));
        // DRAINING rows are not allocatable.
        assert_eq!(rows.alloc_row(), Some(2));
        assert!(rows.finish_drain(r0));
        assert_eq!(rows.alloc_row(), Some(0), "killed row 0 must be handed out next");
    }

    #[test]
    fn stale_kill_cannot_reclaim_new_occupant() {
        // Row freed then re-spawned: a duplicated/stale begin_drain on
        // the row must not resurrect or kill the new LIVE generation -
        // begin_drain is only valid LIVE->DRAINING once.
        let mut rows = DynRows::new();
        let row = rows.alloc_row().unwrap();
        rows.mark_live(row, b"old_gen");
        assert!(rows.begin_drain(row));
        assert!(rows.finish_drain(row));
        // New generation occupies the same row index.
        rows.mark_live(row, b"new_gen");
        assert_eq!(rows.name(row), b"new_gen");
        // A stale finish_drain (from a torn kill reply) is a no-op.
        assert!(!rows.finish_drain(row));
        assert_eq!(rows.state(row), DYN_ROW_LIVE);
    }

    #[test]
    fn begin_drain_rejects_non_live_rows() {
        let mut rows = DynRows::new();
        // FREE row: a kill reply for a never-spawned row is a no-op.
        assert!(!rows.begin_drain(0));
        assert_eq!(rows.state(0), DYN_ROW_FREE);
        // DRAINING row: a duplicate kill reply is a no-op.
        rows.mark_live(0, b"x");
        assert!(rows.begin_drain(0));
        assert!(!rows.begin_drain(0));
        assert_eq!(rows.state(0), DYN_ROW_DRAINING);
    }

    #[test]
    fn table_full_when_all_rows_live() {
        let mut rows = DynRows::new();
        for i in 0..DYN_SPAWN_MAX {
            let row = rows.alloc_row().expect("row available");
            assert_eq!(row, i);
            rows.mark_live(row, b"n");
        }
        assert_eq!(rows.alloc_row(), None);
        assert_eq!(rows.in_use(), DYN_SPAWN_MAX);
    }

    #[test]
    fn tcb_warm_survives_drain_for_rebind() {
        // The TCB object is scheduler-managed and outlives the row
        // generation: after finish_drain the row is FREE but the warm
        // flag keeps telling spawn to rebind via tcb_create.
        let mut rows = DynRows::new();
        assert!(!rows.tcb_warm(0));
        rows.mark_live(0, b"x");
        assert!(rows.tcb_warm(0));
        rows.begin_drain(0);
        rows.finish_drain(0);
        assert!(rows.tcb_warm(0), "TCB cap stays warm across generations");
        assert_eq!(rows.state(0), DYN_ROW_FREE);
    }

    #[test]
    fn name_cleared_on_finish_drain() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"vision_agent");
        assert_eq!(rows.name(0), b"vision_agent");
        rows.begin_drain(0);
        rows.finish_drain(0);
        assert_eq!(rows.name(0), b"");
    }

    #[test]
    fn name_truncates_at_wire_limit() {
        let mut rows = DynRows::new();
        let long = [b'a'; SPAWN_NAME_MAX + 10];
        rows.mark_live(0, &long);
        assert_eq!(rows.name(0).len(), SPAWN_NAME_MAX);
    }

    /// Lane-03 natural exit: a component that terminates itself
    /// (SYS_PROCESS_EXIT — no `kill`) leaves a dead TCB binding; the
    /// spawn-srv sweep's dead-probe then drives the exact transition
    /// scripted here: LIVE → DRAINING → FREE in one request pass, and
    /// the reclaimed row — NOT the next fresh index — is what
    /// `alloc_row` hands the following `run` while a neighbour stays
    /// LIVE.
    #[test]
    fn natural_exit_reclaimed_row_is_lowest_free_for_respawn() {
        let mut rows = DynRows::new();
        let r0 = rows.alloc_row().unwrap();
        rows.mark_live(r0, b"hello"); // parks forever — stays LIVE
        let r1 = rows.alloc_row().unwrap();
        rows.mark_live(r1, b"spawn_exit"); // self-terminating payload
        assert_eq!((r0, r1), (0, 1));
        assert_eq!(rows.in_use(), 2);

        // The sweep's single-pass drain for a dead-probed LIVE row:
        // begin_drain (LIVE→DRAINING) then finish_drain (→FREE) once
        // the revoke pass reports clean — same sequence kill runs.
        assert!(rows.begin_drain(r1));
        assert_eq!(rows.state(r1), DYN_ROW_DRAINING);
        // Mid-drain the row is neither allocatable nor LIVE — `tasks`
        // can never render it "spawned" again.
        assert_ne!(rows.state(r1), DYN_ROW_LIVE);
        assert!(rows.alloc_row() != Some(r1));
        assert!(rows.finish_drain(r1));
        assert_eq!(rows.state(r1), DYN_ROW_FREE);
        assert_eq!(rows.name(r1), b"", "freed row name cleared — tasks shows (free)");
        assert_eq!(rows.in_use(), 1, "only the live neighbour counts");

        // Row reuse is the gate's proof: lowest FREE is row 1, so the
        // next `run hello` must land exactly where the exited component
        // lived — '[spawn-srv] spawned row 1' on serial.
        assert_eq!(rows.alloc_row(), Some(r1));
        rows.mark_live(r1, b"hello");
        assert_eq!(rows.in_use(), 2);
    }

    /// The exit path never issues SYS_TCB_DELETE — the thread is
    /// already gone — but the TCB *cap* is kept (never revoked, never
    /// double-deleted): `tcb_warm` survives the drain so the next spawn
    /// on the row rebinds the scheduler-managed object instead of
    /// retyping a fresh TCB.
    #[test]
    fn natural_exit_drain_keeps_tcb_warm_for_rebind() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"spawn_exit");
        assert!(rows.tcb_warm(r));
        assert!(rows.begin_drain(r));
        assert!(rows.finish_drain(r));
        assert_eq!(rows.state(r), DYN_ROW_FREE);
        assert!(rows.tcb_warm(r), "exit drain must keep the warm TCB cap");
        // And a respawn on the reused row marks LIVE normally.
        rows.mark_live(r, b"hello");
        assert_eq!(rows.state(r), DYN_ROW_LIVE);
    }

    /// Lane-03 round-2 livelock bound: every u64::MAX the kernel's
    /// SYS_CNODE_REVOKE returns names a permanent condition (empty
    /// slot, dead CDT node, out of range — cap/space.rs
    /// `revoke_cap_in_slot` has no transient refusal), and an
    /// already-cleared slot keeps answering MAX on every later pass —
    /// so an unbounded DRAINING retry can never converge. The model
    /// must convert DRAIN_RETRY_MAX consecutive failures into the
    /// terminal DEAD verdict, reporting the transition edge exactly
    /// once.
    #[test]
    fn drain_retry_bound_transitions_to_dead() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"stuck");
        assert!(rows.begin_drain(r));
        assert_eq!(rows.state(r), DYN_ROW_DRAINING);

        // Failures 1..MAX-1 keep the row DRAINING and count up.
        for n in 1..DRAIN_RETRY_MAX {
            assert!(
                !rows.note_reap_failure(r),
                "failure {n} must not transition before the bound"
            );
            assert_eq!(rows.state(r), DYN_ROW_DRAINING);
            assert_eq!(rows.drain_fails(r), n);
        }
        // The bound-th failure transitions once — the print-once edge.
        assert!(rows.note_reap_failure(r));
        assert_eq!(rows.state(r), DYN_ROW_DEAD);
        // Idempotent verdict: further calls never resurrect, never
        // re-report the edge, and the fail count reads 0 off DRAINING.
        assert!(!rows.note_reap_failure(r));
        assert_eq!(rows.drain_fails(r), 0);
        // A stale finish_drain on the dead row is a no-op — DEAD is
        // terminal, not a drain phase.
        assert!(!rows.finish_drain(r));
        assert_eq!(rows.state(r), DYN_ROW_DEAD);
    }

    /// A DEAD row is permanently retired: `alloc_row` never hands it
    /// out (a stale cap could still occupy its slots and collide with
    /// retype — the honest answer is to lose the row), `begin_drain`
    /// cannot re-enter a drain, and it still counts as in-use.
    #[test]
    fn dead_row_never_reallocates() {
        let mut rows = DynRows::new();
        let r0 = rows.alloc_row().unwrap();
        rows.mark_live(r0, b"doomed");
        assert!(rows.begin_drain(r0));
        for _ in 0..DRAIN_RETRY_MAX {
            rows.note_reap_failure(r0);
        }
        assert_eq!(rows.state(r0), DYN_ROW_DEAD);
        assert_eq!(rows.in_use(), 1, "DEAD rows stay in-use — never free");

        // Next alloc skips the dead row entirely.
        assert_eq!(rows.alloc_row(), Some(1));
        rows.mark_live(1, b"hello");
        // Kill on a DEAD index fails the not-running gate the same way
        // a FREE index does — state is not LIVE.
        assert!(!rows.begin_drain(r0));
        assert_eq!(rows.state(r0), DYN_ROW_DEAD);
    }

    /// Failure counts do not leak across lifecycle edges: a drain that
    /// converges before the bound resets the counter, and a fresh
    /// drain cycle on a later generation gets the full budget again.
    #[test]
    fn reap_failure_count_resets_on_drain_edges() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"flaky");
        assert!(rows.begin_drain(r));
        // Some failures, then a clean pass — row graduates FREE with
        // the counter reset.
        for _ in 0..(DRAIN_RETRY_MAX - 1) {
            assert!(!rows.note_reap_failure(r));
        }
        assert!(rows.finish_drain(r));
        assert_eq!(rows.state(r), DYN_ROW_FREE);
        assert_eq!(rows.drain_fails(r), 0);

        // New generation, new drain: full DRAIN_RETRY_MAX budget —
        // the earlier failures did not erode it.
        rows.mark_live(r, b"flaky2");
        assert!(rows.begin_drain(r));
        assert_eq!(rows.drain_fails(r), 0);
        for n in 1..DRAIN_RETRY_MAX {
            assert!(!rows.note_reap_failure(r), "fresh budget at failure {n}");
        }
        assert!(rows.note_reap_failure(r));
        assert_eq!(rows.state(r), DYN_ROW_DEAD);
    }

    /// The sweep's counter only advances while DRAINING: calls on
    /// LIVE or FREE rows are no-ops, so the request-side sweep and
    /// the periodic deadline wake can both probe unconditionally.
    #[test]
    fn reap_failure_ignores_non_draining_rows() {
        let mut rows = DynRows::new();
        assert!(!rows.note_reap_failure(0), "FREE row must be a no-op");
        rows.mark_live(0, b"x");
        assert!(!rows.note_reap_failure(0), "LIVE row must be a no-op");
        assert_eq!(rows.state(0), DYN_ROW_LIVE);
    }
}
