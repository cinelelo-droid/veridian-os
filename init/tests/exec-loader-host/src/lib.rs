//! Host tests for the init loader's validated ELF64 `PT_LOAD` planner
//! (`init/src/elfplan.rs`), included by `#[path]` — the same code that
//! `spawn_agent`/`spawn_virtio_driver` run at ring 3 during boot.

#[path = "../../../src/elfplan.rs"]
pub mod elfplan;

#[path = "../../../src/dynrows.rs"]
pub mod dynrows;

#[path = "../../../src/spawnwire.rs"]
pub mod spawnwire;

#[path = "../../../src/frameut.rs"]
pub mod frameut;
#[path = "../../../src/shellkeys.rs"]
pub mod shellkeys;

#[cfg(test)]
mod shell_tests;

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
        rows.mark_live(r0, b"vision_agent", b"");
        let r1 = rows.alloc_row().unwrap();
        rows.mark_live(r1, b"hello", b"");
        assert_eq!((r0, r1), (0, 1));
        assert_eq!(rows.in_use(), 2);

        assert!(rows.begin_drain(r0, DYN_CAUSE_KILLED));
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
        rows.mark_live(row, b"old_gen", b"");
        assert!(rows.begin_drain(row, DYN_CAUSE_KILLED));
        assert!(rows.finish_drain(row));
        // New generation occupies the same row index.
        rows.mark_live(row, b"new_gen", b"");
        assert_eq!(rows.name(row), b"new_gen");
        // A stale finish_drain (from a torn kill reply) is a no-op.
        assert!(!rows.finish_drain(row));
        assert_eq!(rows.state(row), DYN_ROW_LIVE);
    }

    #[test]
    fn begin_drain_rejects_non_live_rows() {
        let mut rows = DynRows::new();
        // FREE row: a kill reply for a never-spawned row is a no-op.
        assert!(!rows.begin_drain(0, DYN_CAUSE_KILLED));
        assert_eq!(rows.state(0), DYN_ROW_FREE);
        // DRAINING row: a duplicate kill reply is a no-op.
        rows.mark_live(0, b"x", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_KILLED));
        assert!(!rows.begin_drain(0, DYN_CAUSE_KILLED));
        assert_eq!(rows.state(0), DYN_ROW_DRAINING);
    }

    #[test]
    fn table_full_when_all_rows_live() {
        let mut rows = DynRows::new();
        for i in 0..DYN_SPAWN_MAX {
            let row = rows.alloc_row().expect("row available");
            assert_eq!(row, i);
            rows.mark_live(row, b"n", b"");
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
        rows.mark_live(0, b"x", b"");
        assert!(rows.tcb_warm(0));
        rows.begin_drain(0, DYN_CAUSE_KILLED);
        rows.finish_drain(0);
        assert!(rows.tcb_warm(0), "TCB cap stays warm across generations");
        assert_eq!(rows.state(0), DYN_ROW_FREE);
    }

    #[test]
    fn name_cleared_on_finish_drain() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"vision_agent", b"");
        assert_eq!(rows.name(0), b"vision_agent");
        rows.begin_drain(0, DYN_CAUSE_KILLED);
        rows.finish_drain(0);
        assert_eq!(rows.name(0), b"");
    }

    #[test]
    fn name_truncates_at_wire_limit() {
        let mut rows = DynRows::new();
        let long = [b'a'; SPAWN_NAME_MAX + 10];
        rows.mark_live(0, &long, b"");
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
        rows.mark_live(r0, b"hello", b""); // parks forever — stays LIVE
        let r1 = rows.alloc_row().unwrap();
        rows.mark_live(r1, b"spawn_exit", b""); // self-terminating payload
        assert_eq!((r0, r1), (0, 1));
        assert_eq!(rows.in_use(), 2);

        // The sweep's single-pass drain for a dead-probed LIVE row:
        // begin_drain (LIVE→DRAINING) then finish_drain (→FREE) once
        // the revoke pass reports clean — same sequence kill runs.
        // The dead-probe path records DYN_CAUSE_EXITED.
        assert!(rows.begin_drain(r1, DYN_CAUSE_EXITED));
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
        rows.mark_live(r1, b"hello", b"");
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
        rows.mark_live(r, b"spawn_exit", b"");
        assert!(rows.tcb_warm(r));
        assert!(rows.begin_drain(r, DYN_CAUSE_EXITED));
        assert!(rows.finish_drain(r));
        assert_eq!(rows.state(r), DYN_ROW_FREE);
        assert!(rows.tcb_warm(r), "exit drain must keep the warm TCB cap");
        // And a respawn on the reused row marks LIVE normally.
        rows.mark_live(r, b"hello", b"");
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
        rows.mark_live(r, b"stuck", b"");
        assert!(rows.begin_drain(r, DYN_CAUSE_KILLED));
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
        rows.mark_live(r0, b"doomed", b"");
        assert!(rows.begin_drain(r0, DYN_CAUSE_KILLED));
        for _ in 0..DRAIN_RETRY_MAX {
            rows.note_reap_failure(r0);
        }
        assert_eq!(rows.state(r0), DYN_ROW_DEAD);
        assert_eq!(rows.in_use(), 1, "DEAD rows stay in-use — never free");

        // Next alloc skips the dead row entirely.
        assert_eq!(rows.alloc_row(), Some(1));
        rows.mark_live(1, b"hello", b"");
        // Kill on a DEAD index fails the not-running gate the same way
        // a FREE index does — state is not LIVE.
        assert!(!rows.begin_drain(r0, DYN_CAUSE_KILLED));
        assert_eq!(rows.state(r0), DYN_ROW_DEAD);
    }

    /// Failure counts do not leak across lifecycle edges: a drain that
    /// converges before the bound resets the counter, and a fresh
    /// drain cycle on a later generation gets the full budget again.
    #[test]
    fn reap_failure_count_resets_on_drain_edges() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"flaky", b"");
        assert!(rows.begin_drain(r, DYN_CAUSE_KILLED));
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
        rows.mark_live(r, b"flaky2", b"");
        assert!(rows.begin_drain(r, DYN_CAUSE_KILLED));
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
        rows.mark_live(0, b"x", b"");
        assert!(!rows.note_reap_failure(0), "LIVE row must be a no-op");
        assert_eq!(rows.state(0), DYN_ROW_LIVE);
    }

    // ---- lane-03 alloc-vs-drain contract pins ----
    //
    // spawn_op_run / spawn_op_kill live in init/src/main.rs and cannot
    // be mounted here (they issue cap syscalls); what IS host-testable
    // is the state machine those ops compose. The tests below pin the
    // exact primitives the ops rely on:
    //   * spawn_op_run claims a row ONLY via alloc_row() → a FREE row;
    //     DRAINING/DEAD/LIVE are invisible to it, so a spawn can never
    //     alias a dying generation's TCB/VSpace/frames.
    //   * spawn_op_kill gates on state() == DYN_ROW_LIVE before issuing
    //     SYS_TCB_DELETE; DRAINING answers SPAWN_REPLY_DRAINING (12 — 10/11 are TOO_BIG/BINARY on integration),
    //     anything else SPAWN_REPLY_NOT_RUNNING (8) — never a second
    //     teardown.
    //   * an all-non-FREE table yields alloc_row() == None → the op's
    //     bounded SPAWN_REPLY_TABLE_FULL answer, never a wedge.

    /// Full state matrix: with one row in each state, alloc_row claims
    /// the FREE row and nothing else — DRAINING mid-reap, LIVE, and
    /// DEAD are all invisible to `run`.
    #[test]
    fn alloc_row_claims_only_free_in_mixed_table() {
        let mut rows = DynRows::new();
        // Row 0: DRAINING (killed, revoke pass in flight).
        rows.mark_live(0, b"dying", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_KILLED));
        // Row 1: LIVE.
        rows.mark_live(1, b"alive", b"");
        // Row 2: left FREE — the only claimable row.
        // Row 3: DEAD (drain retry bound fired).
        rows.mark_live(3, b"doomed", b"");
        assert!(rows.begin_drain(3, DYN_CAUSE_KILLED));
        for _ in 0..DRAIN_RETRY_MAX {
            rows.note_reap_failure(3);
        }
        assert_eq!(rows.state(3), DYN_ROW_DEAD);

        assert_eq!(
            rows.alloc_row(),
            Some(2),
            "alloc must skip DRAINING row 0, LIVE row 1, DEAD row 3"
        );
        // Committing the spawn on row 2 must not disturb the others.
        rows.mark_live(2, b"new_gen", b"");
        assert_eq!(rows.state(0), DYN_ROW_DRAINING);
        assert_eq!(rows.state(1), DYN_ROW_LIVE);
        assert_eq!(rows.state(3), DYN_ROW_DEAD);
        assert_eq!(rows.alloc_row(), None, "table now fully non-FREE");
    }

    /// The mid-reap window: a row sits DRAINING while its revoke pass
    /// retries. alloc_row never hands it out across the whole window;
    /// only finish_drain (the sweep's clean pass) makes it claimable —
    /// and then it is the LOWEST free row, so the reused slot is the
    /// honest answer to the next `run`.
    #[test]
    fn draining_row_invisible_to_alloc_until_reap_converges() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"first", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_KILLED));
        assert_eq!(rows.state(0), DYN_ROW_DRAINING);
        // Across repeated alloc probes mid-reap the row stays hidden —
        // the drain may take several 250ms sweeps to converge.
        for _ in 0..DRAIN_RETRY_MAX - 1 {
            assert!(!rows.note_reap_failure(0));
            assert_eq!(rows.alloc_row(), Some(1), "row 0 must stay unclaimable mid-reap");
        }
        // The converged reap: FREE, then immediately the lowest claim.
        assert!(rows.finish_drain(0));
        assert_eq!(rows.alloc_row(), Some(0), "reclaimed row is the next spawn's slot");
    }

    /// `kill` on a DRAINING row: the state machine refuses a second
    /// drain entry — begin_drain is a no-op off LIVE, so even a caller
    /// that skipped the LIVE gate could not start a concurrent
    /// teardown. spawn_op_kill's gate (state != LIVE → refuse) makes
    /// that refusal the wire-level SPAWN_REPLY_DRAINING verdict; this
    /// pin proves the model underneath it can never double-reap.
    #[test]
    fn kill_during_drain_runs_no_second_teardown() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"victim", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_KILLED), "first teardown owns the row");
        assert_eq!(rows.state(0), DYN_ROW_DRAINING);

        // A second kill observes DRAINING: the gate refuses before any
        // SYS_TCB_DELETE, and begin_drain's own no-op is the backstop —
        // the drain continues with ONE owner.
        assert!(
            !rows.begin_drain(0, DYN_CAUSE_KILLED),
            "second drain entry must be refused — teardown already in flight"
        );
        assert_eq!(rows.state(0), DYN_ROW_DRAINING);
        assert_eq!(rows.drain_fails(0), 0, "refused kill must not perturb the drain");

        // The in-flight drain completes normally and frees the row.
        assert!(rows.finish_drain(0));
        assert_eq!(rows.state(0), DYN_ROW_FREE);
        assert_eq!(rows.alloc_row(), Some(0), "row reusable after single teardown");
    }

    /// All four rows DRAINING at once + a `run` request: alloc_row
    /// answers None — the bounded SPAWN_REPLY_TABLE_FULL the shell
    /// renders as 'spawn table full'. The endpoint loop never waits on
    /// a drain; each 250ms sweep wake retries the revoke passes, and
    /// the FIRST converged row becomes claimable — progress is
    /// guaranteed by the deadline, never by blocking the request.
    #[test]
    fn all_rows_draining_spawn_exhausted_then_progress() {
        let mut rows = DynRows::new();
        for i in 0..DYN_SPAWN_MAX {
            rows.mark_live(i, b"draining", b"");
            assert!(rows.begin_drain(i, DYN_CAUSE_KILLED));
        }
        assert_eq!(rows.in_use(), DYN_SPAWN_MAX);
        assert_eq!(
            rows.alloc_row(),
            None,
            "all-DRAINING table must answer exhausted — bounded refusal, not a wedge"
        );

        // Sweep convergence frees row 0 first; the NEXT request then
        // claims it — retry-on-next-sweep, not a stuck endpoint.
        assert!(rows.finish_drain(0));
        assert_eq!(rows.alloc_row(), Some(0));
        // Rows still draining stay hidden until their own pass cleans.
        assert_eq!(rows.state(1), DYN_ROW_DRAINING);
        assert_eq!(rows.in_use(), DYN_SPAWN_MAX - 1);
    }

    /// DEAD rows are never claimable — even when they are the only
    /// non-FREE occupants left. An all-DEAD table is as exhausted as
    /// an all-LIVE one: alloc_row answers None forever rather than
    /// risking a retype collision with a stale surviving cap.
    #[test]
    fn all_dead_table_is_permanently_exhausted() {
        let mut rows = DynRows::new();
        for i in 0..DYN_SPAWN_MAX {
            rows.mark_live(i, b"doomed", b"");
            assert!(rows.begin_drain(i, DYN_CAUSE_KILLED));
            for _ in 0..DRAIN_RETRY_MAX {
                rows.note_reap_failure(i);
            }
            assert_eq!(rows.state(i), DYN_ROW_DEAD);
        }
        assert_eq!(rows.in_use(), DYN_SPAWN_MAX);
        assert_eq!(rows.alloc_row(), None, "DEAD rows never return to the alloc pool");
        // No transition can resurrect them for allocation.
        for i in 0..DYN_SPAWN_MAX {
            assert!(!rows.begin_drain(i, DYN_CAUSE_KILLED));
            assert!(!rows.finish_drain(i));
            assert_eq!(rows.state(i), DYN_ROW_DEAD);
        }
        assert_eq!(rows.alloc_row(), None);
    }

    /// Generation isolation across a drain: row 0 mid-reap while its
    /// neighbour runs a fresh generation. The DRAINING row's counters,
    /// name, and terminal transitions never leak into the LIVE row —
    /// the dying generation cannot alias the new one's slot state.
    #[test]
    fn draining_row_never_aliases_live_neighbour_generation() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"old_gen", b"");
        rows.mark_live(1, b"new_gen", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_KILLED));
        // Drive row 0's drain to the DEAD bound while row 1 runs.
        for _ in 0..DRAIN_RETRY_MAX {
            rows.note_reap_failure(0);
        }
        assert_eq!(rows.state(0), DYN_ROW_DEAD);
        assert_eq!(rows.state(1), DYN_ROW_LIVE);
        assert_eq!(rows.name(1), b"new_gen", "live generation untouched by row 0's death");
        assert_eq!(rows.drain_fails(1), 0);
        assert!(rows.tcb_warm(1), "live row's warm cap never cleared by neighbour's drain");
    }

    /// The spawn-failure path (spawn_op_run): a claimed-but-never-LIVE
    /// row stays FREE and clear_tcb_warm marks it cold — the loader's
    /// rollback journal revoked the row's TCB cap, so the next spawn
    /// must retype rather than rebind. Pin both halves: the row is
    /// immediately reclaimable AND the warm flag clears on a non-LIVE
    /// row only.
    #[test]
    fn spawn_failure_row_reclaimable_and_cold() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        // Simulate a prior generation leaving the warm flag behind.
        rows.mark_live(r, b"prior", b"");
        assert!(rows.tcb_warm(r));
        assert!(rows.begin_drain(r, DYN_CAUSE_KILLED));
        assert!(rows.finish_drain(r));
        // Spawn claims the warm row, spawn_component fails, rollback
        // revokes the TCB cap → the row stays FREE but must go cold.
        rows.clear_tcb_warm(r);
        assert_eq!(rows.state(r), DYN_ROW_FREE, "failed spawn never leaves LIVE");
        assert!(!rows.tcb_warm(r), "revoked TCB cap means next spawn retypes");
        // And it is handed out again immediately — no leak per failure.
        assert_eq!(rows.alloc_row(), Some(r));
    }

    /// A DRAINING row keeps its name and warm TCB flag so `tasks`
    /// renders 'draining f=N/8' against the component that is actually
    /// dying — the verdict display never collapses to '(free)' while
    /// teardown is in flight.
    #[test]
    fn draining_row_keeps_identity_for_tasks_display() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"vision_agent", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_KILLED));
        assert_eq!(rows.name(0), b"vision_agent", "name survives the drain for display");
        assert!(rows.tcb_warm(0), "TCB cap stays warm through teardown");
        assert!(!rows.note_reap_failure(0), "one failure is below the DEAD bound");
        assert_eq!(rows.drain_fails(0), 1);
        assert_eq!(rows.name(0), b"vision_agent");
        // Only finish_drain clears the identity — mid-drain is honest.
        assert!(rows.finish_drain(0));
        assert_eq!(rows.name(0), b"");
    }

    // ---- lane-03 round-4 exit-cause reporting pins ----
    //
    // The kernel's post-mortem surface is a dead TCB *binding* — it
    // cannot distinguish SYS_PROCESS_EXIT from an external delete, and
    // the pending-exit record carries no cause bit. Attribution is
    // therefore by WHO drove the teardown on the table's single
    // accessor: spawn_op_kill records KILLED after its SYS_TCB_DELETE,
    // the sweep's dead-probe records EXITED. `last_*` is snapshotted
    // at the LIVE→DRAINING edge so a reaped row still reports
    // 'last: <name> <cause>' after `finish_drain` frees it.

    /// Kill path: begin_drain(KILLED) records the cause and the dying
    /// generation's name at the drain edge; the epitaph survives
    /// finish_drain (which clears the live name) so the FREE row still
    /// reports `last: vision_agent killed`.
    #[test]
    fn kill_records_last_cause_and_name_across_reap() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"vision_agent", b"");
        assert_eq!(rows.last_cause(r), DYN_CAUSE_NONE, "no epitaph while live");
        assert!(rows.begin_drain(r, DYN_CAUSE_KILLED));
        assert_eq!(rows.last_cause(r), DYN_CAUSE_KILLED);
        assert_eq!(rows.last_name(r), b"vision_agent", "dying name snapshotted at the edge");
        assert!(rows.finish_drain(r));
        assert_eq!(rows.state(r), DYN_ROW_FREE);
        assert_eq!(rows.name(r), b"", "live name clears on free");
        assert_eq!(rows.last_cause(r), DYN_CAUSE_KILLED);
        assert_eq!(rows.last_name(r), b"vision_agent", "epitaph survives the reap");
    }

    /// Sweep dead-probe path: a binding that died with no kill in
    /// flight records EXITED — self-exit (SYS_PROCESS_EXIT) and any
    /// external teardown init did not drive both honestly read
    /// "exited" from this table's vantage.
    #[test]
    fn dead_probe_records_exited_cause() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"spawn_exit", b"");
        assert!(rows.begin_drain(r, DYN_CAUSE_EXITED));
        assert!(rows.finish_drain(r));
        assert_eq!(rows.last_cause(r), DYN_CAUSE_EXITED);
        assert_eq!(rows.last_name(r), b"spawn_exit");
    }

    /// A stale/duplicated begin_drain on a non-LIVE row must not
    /// overwrite the recorded epitaph — the first teardown owns the
    /// verdict.
    #[test]
    fn stale_drain_entry_cannot_rewrite_cause() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"x", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_KILLED));
        // DRAINING: a second entry is a no-op AND keeps the cause.
        assert!(!rows.begin_drain(0, DYN_CAUSE_EXITED));
        assert_eq!(rows.last_cause(0), DYN_CAUSE_KILLED);
        assert!(rows.finish_drain(0));
        // FREE: same refusal — no epitaph rewrite after the reap.
        assert!(!rows.begin_drain(0, DYN_CAUSE_EXITED));
        assert_eq!(rows.last_cause(0), DYN_CAUSE_KILLED);
    }

    /// Cause cleared on reuse: `mark_live` resets the epitaph — the
    /// `last:` field answers for the row's most recent teardown only
    /// until a new generation claims the slot. The cleared row then
    /// records the NEW generation's own cause on its next teardown.
    #[test]
    fn mark_live_clears_epitaph_on_row_reuse() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"hello", b"");
        assert!(rows.begin_drain(r, DYN_CAUSE_KILLED));
        assert!(rows.finish_drain(r));
        assert_eq!(rows.last_cause(r), DYN_CAUSE_KILLED);

        // Reuse: the next spawn's generation owns the row now.
        assert_eq!(rows.alloc_row(), Some(r));
        rows.mark_live(r, b"world", b"");
        assert_eq!(rows.last_cause(r), DYN_CAUSE_NONE, "stale epitaph must not shadow the live generation");
        assert_eq!(rows.last_name(r), b"");
        assert!(!rows.faulted(r), "stale fault flag must not shadow the live generation");

        // Gen 2 exits on its own — fresh epitaph, not the stale kill.
        assert!(rows.begin_drain(r, DYN_CAUSE_EXITED));
        assert!(rows.finish_drain(r));
        assert_eq!(rows.last_cause(r), DYN_CAUSE_EXITED);
        assert_eq!(rows.last_name(r), b"world");
    }

    /// DEAD row + cause: a killed row whose revoke passes refuse to
    /// the bound lands DEAD still carrying `last: killed` — the
    /// terminal verdict names how the generation died AND that its
    /// teardown never converged.
    #[test]
    fn dead_row_keeps_cause_for_terminal_display() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"doomed", b"");
        assert!(rows.begin_drain(r, DYN_CAUSE_KILLED));
        for _ in 0..DRAIN_RETRY_MAX {
            rows.note_reap_failure(r);
        }
        assert_eq!(rows.state(r), DYN_ROW_DEAD);
        assert_eq!(rows.last_cause(r), DYN_CAUSE_KILLED);
        assert_eq!(rows.last_name(r), b"doomed");
        // An exited generation that hits the bound reports 'exited'.
        rows.mark_live(1, b"spawn_exit", b"");
        assert!(rows.begin_drain(1, DYN_CAUSE_EXITED));
        for _ in 0..DRAIN_RETRY_MAX {
            rows.note_reap_failure(1);
        }
        assert_eq!(rows.state(1), DYN_ROW_DEAD);
        assert_eq!(rows.last_cause(1), DYN_CAUSE_EXITED);
    }

    /// Fault surfacing: a fault-parked thread keeps its TCB binding
    /// alive — the dead-probe can't see it and it is NOT an exit
    /// (resumable via SYS_TCB_FAULT_REPLY). note_faulted marks the
    /// LIVE row for the `faulted` render; clear_faulted restores
    /// `spawned` once a handler resumes it; begin_drain clears the
    /// flag — a dead thread is no longer parked.
    #[test]
    fn faulted_flag_marks_live_row_then_clears() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"crasher", b"");
        assert!(!rows.faulted(0));
        // Probe found a snapshot: parked on vector 14 (#PF).
        rows.note_faulted(0, 14, 0x4012_3456);
        assert!(rows.faulted(0));
        // Probe found none after a fault-reply resume: back to spawned.
        rows.clear_faulted(0);
        assert!(!rows.faulted(0));
        rows.note_faulted(0, 6, 0x4000_00ff);
        assert!(rows.faulted(0));
        // Supervisor kills the parked row: dead is not parked.
        assert!(rows.begin_drain(0, DYN_CAUSE_KILLED));
        assert!(!rows.faulted(0));
        assert_eq!(rows.last_cause(0), DYN_CAUSE_KILLED);
        // Off-LIVE probes can't resurrect the flag.
        rows.note_faulted(0, 13, 0xdead_beef);
        assert!(!rows.faulted(0));
    }

    /// LANE-09 `mem`: the per-row mapped-page footprint recorded at
    /// spawn commit (`spawn_component`'s Ok payload -> note_mapped).
    /// LIVE-gated like note_faulted, reset by mark_live on reuse, and
    /// never resurrected onto a draining generation.
    #[test]
    fn mapped_pages_recorded_then_reaped() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"fault_probe", b"");
        assert_eq!(rows.mapped_pages(r), 0);
        rows.note_mapped(r, 72);
        assert_eq!(rows.mapped_pages(r), 72);
        // Kill the generation: the footprint dies with the row.
        assert!(rows.begin_drain(r, DYN_CAUSE_KILLED));
        assert_eq!(rows.mapped_pages(r), 0);
        // A stale record must not land on the draining row.
        rows.note_mapped(r, 999);
        assert_eq!(rows.mapped_pages(r), 0);
        assert!(rows.finish_drain(r));
        // Reuse: the new generation's own figure, never the residue.
        rows.mark_live(r, b"hello", b"");
        assert_eq!(rows.mapped_pages(r), 0);
        rows.note_mapped(r, 40);
        assert_eq!(rows.mapped_pages(r), 40);
    }

    /// `write_tasks_row` is the byte-exact `tasks` line format —
    /// spawn_op_tasks emits it verbatim. Pin every rendered shape:
    /// virgin FREE, FREE+epitaph, LIVE spawned/faulted, DRAINING,
    /// DEAD+cause.
    #[test]
    fn tasks_row_format_pins() {
        fn render(rows: &DynRows, r: usize) -> String {
            let mut s = String::new();
            rows.write_tasks_row(r, &mut |b| s.push(b as char));
            s
        }

        // Virgin row: plain (free), no epitaph.
        let mut rows = DynRows::new();
        assert_eq!(render(&rows, 0), "  [0]  (free)\r\n");

        // Natural exit: reaped row keeps the exit epitaph.
        rows.mark_live(0, b"spawn_exit", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_EXITED));
        // Mid-drain the dying generation still owns the display name.
        assert_eq!(
            render(&rows, 0),
            "  [0]  spawn_exit  tcb_slot=251  draining f=0/8\r\n"
        );
        assert!(rows.finish_drain(0));
        assert_eq!(
            render(&rows, 0),
            "  [0]  (free)  last: spawn_exit exited\r\n"
        );

        // Kill path: 'killed' word on the freed row.
        rows.mark_live(1, b"hello", b"");
        assert!(rows.begin_drain(1, DYN_CAUSE_KILLED));
        assert!(rows.finish_drain(1));
        assert_eq!(
            render(&rows, 1),
            "  [1]  (free)  last: hello killed\r\n"
        );

        // LIVE row renders 'spawned'; a parked fault renders
        // 'faulted vec=<v> rip=0x<rip>' — lowercase hex, no pad.
        rows.mark_live(2, b"crasher", b"");
        assert_eq!(
            render(&rows, 2),
            "  [2]  crasher  tcb_slot=271  spawned\r\n"
        );
        rows.note_faulted(2, 14, 0x0000_0000_0040_1234);
        assert_eq!(
            render(&rows, 2),
            "  [2]  crasher  tcb_slot=271  faulted vec=14 rip=0x401234\r\n"
        );

        // DEAD row: name + tcb_slot kept, verdict text, then the
        // recorded cause — '[3] doomed ... DEAD ... last: killed'.
        rows.mark_live(3, b"doomed", b"");
        assert!(rows.begin_drain(3, DYN_CAUSE_KILLED));
        for _ in 0..DRAIN_RETRY_MAX {
            rows.note_reap_failure(3);
        }
        assert_eq!(
            render(&rows, 3),
            "  [3]  doomed  tcb_slot=281  \
             DEAD (drain retry bound - row retired)  last: killed\r\n"
        );

        // Reused row drops the epitaph — the live generation owns it.
        rows.mark_live(0, b"world", b"");
        assert_eq!(
            render(&rows, 0),
            "  [0]  world  tcb_slot=251  spawned\r\n"
        );
    }


    /// LANE-09 spawn-pool reset gate (`pool_resettable`): a LIVE or
    /// DRAINING row can still own pool objects, so the whole-pool
    /// `SYS_UNTYPED_RESET` must not even be attempted — reset-while-
    /// live is refused by construction at the init layer, and by the
    /// kernel's live-children scan at the syscall layer. A DEAD row
    /// does NOT gate: its residue is a permanently refusing slot, and
    /// the kernel's scan is authoritative on whether it still pins
    /// the pool (busy verdict -> retried next sweep).
    #[test]
    fn pool_reset_gate_requires_no_live_or_draining() {
        let mut rows = DynRows::new();
        assert!(rows.pool_resettable(), "empty table must allow reset");

        let r0 = rows.alloc_row().unwrap();
        rows.mark_live(r0, b"gen_one", b"");
        assert!(!rows.pool_resettable(), "LIVE row blocks the reset");

        assert!(rows.begin_drain(r0, DYN_CAUSE_KILLED));
        assert!(
            !rows.pool_resettable(),
            "DRAINING row blocks the reset — revokes still in flight"
        );

        assert!(rows.finish_drain(r0));
        assert!(rows.pool_resettable(), "all-FREE table allows reset");

        // A DEAD row — drain retries exhausted, residue possibly held —
        // does not gate the ATTEMPT: the kernel's live-children scan
        // decides whether its objects actually pin the pool.
        let r1 = rows.alloc_row().unwrap();
        rows.mark_live(r1, b"doomed", b"");
        assert!(rows.begin_drain(r1, DYN_CAUSE_KILLED));
        for _ in 0..DRAIN_RETRY_MAX {
            rows.note_reap_failure(r1);
        }
        assert_eq!(rows.state(r1), DYN_ROW_DEAD);
        assert!(
            rows.pool_resettable(),
            "DEAD row leaves the reset attempt to the kernel's scan"
        );
    }
}

/// Lane-03 argv handoff: wire-shape and shell-split tests over the
/// production `init/src/spawnwire.rs` (the same module the spawn
/// service decodes with), plus the syscall-abi argv descriptor the
/// loader packs and the kernel validates.
#[cfg(test)]
mod spawnwire_tests {
    use super::spawnwire::*;
    use super::dynrows::SPAWN_NAME_MAX;
    use veridian_shared::syscall_abi::{
        unpack_user_argv, pack_user_argv, USER_ARGV_MAX_LEN,
    };

    const SPAWN_OP_RUN: u64 = 1;

    /// Words view as `RecvOutput` would present it: words[0] = op,
    /// words[1..=7] = extras.
    fn req_words(name: &[u8], arg_len: u64) -> [u64; 8] {
        let extras = encode_run_extras(name, arg_len);
        let mut w = [0u64; 8];
        w[0] = SPAWN_OP_RUN;
        w[1..8].copy_from_slice(&extras);
        w
    }

    #[test]
    fn run_encode_decode_round_trip() {
        let w = req_words(b"hello", 7);
        // recv_length = 1 + extra_words: a full argv send carries 8.
        let r = decode_run(&w, 8).expect("decodes");
        assert_eq!(&r.name[..r.name_len], b"hello");
        assert_eq!(r.arg_len, 7);
    }

    #[test]
    fn run_legacy_short_send_decodes_no_args() {
        // A pre-argv client sends only ceil(name_len/8) extras. With a
        // 5-byte name that is one extra -> recv_length = 2; even if
        // word 7 contained garbage the decoder must not read it.
        let mut w = req_words(b"hello", u64::MAX);
        w[7] = 0xDEAD_BEEF;
        let r = decode_run(&w, 2).expect("legacy decodes");
        assert_eq!(&r.name[..r.name_len], b"hello");
        assert_eq!(r.arg_len, 0);
    }

    #[test]
    fn run_no_arg_new_client_also_decodes() {
        // The merged shell transmits ceil(name/8) extras when there is
        // no tail -- indistinguishable from a legacy client, correctly
        // meaning arg_len == 0.
        let w = req_words(b"hello", 0);
        let r = decode_run(&w, 1 + 1).expect("decodes");
        assert_eq!(r.arg_len, 0);
    }

    #[test]
    fn run_oversize_arg_len_refused() {
        let w = req_words(b"hello", SPAWN_ARGS_MAX + 1);
        assert_eq!(decode_run(&w, 8), Err(DecodeError::ArgsOversize));
        // And the bound itself still passes.
        let w = req_words(b"hello", SPAWN_ARGS_MAX);
        assert_eq!(decode_run(&w, 8).expect("at bound").arg_len, SPAWN_ARGS_MAX);
    }

    #[test]
    fn run_48_byte_name_cannot_bleed_into_word7() {
        // 48 bytes fill words 1..=6 exactly; word 7 must still decode
        // as arg_len, not name byte 49.
        let name = [b'a'; SPAWN_NAME_MAX];
        let w = req_words(&name, 3);
        let r = decode_run(&w, 8).expect("decodes");
        assert_eq!(r.name_len, SPAWN_NAME_MAX);
        assert_eq!(&r.name[..r.name_len], &name[..]);
        assert_eq!(r.arg_len, 3);
    }

    #[test]
    fn split_run_tail_cases() {
        assert_eq!(split_run_tail(b"hello"), (&b"hello"[..], &b""[..]));
        assert_eq!(
            split_run_tail(b"hello foo bar"),
            (&b"hello"[..], &b"foo bar"[..])
        );
        // Leading spaces in the tail collapse; interior spacing is
        // verbatim (the child sees 'a  b').
        assert_eq!(
            split_run_tail(b"hello   a  b"),
            (&b"hello"[..], &b"a  b"[..])
        );
        assert_eq!(split_run_tail(b"hello "), (&b"hello"[..], &b""[..]));
        // A leading-space tail means an empty name -- the caller
        // rejects name_len == 0.
        assert_eq!(split_run_tail(b" x"), (&b""[..], &b"x"[..]));
    }

    #[test]
    fn argv_descriptor_round_trip() {
        let desc = pack_user_argv(0x7FFF_F000_0000, 7).expect("packs");
        assert_eq!(unpack_user_argv(desc), Some((0x7FFF_F000_0000, 7)));
    }

    #[test]
    fn argv_descriptor_bounds() {
        // Legacy no-args form.
        assert_eq!(unpack_user_argv(0), Some((0, 0)));
        // Null VA with a len is malformed.
        assert_eq!(pack_user_argv(0, 4), None);
        // len 0 with a VA is malformed.
        assert_eq!(pack_user_argv(0x1000, 0), None);
        // Over-bound lengths refuse at pack AND at unpack.
        assert_eq!(pack_user_argv(0x1000, USER_ARGV_MAX_LEN + 1), None);
        assert_eq!(
            unpack_user_argv((USER_ARGV_MAX_LEN + 1) << 48 | 0x1000),
            None
        );
        // Non-canonical (top-half 48-bit) VAs refuse.
        assert_eq!(pack_user_argv(0x8000_0000_0000, 4), None);
    }
}

/// Lane-03 argv tag on the dynamic task table: a LIVE row renders the
/// bounded tag, truncation marks `...`, and non-printable bytes are
/// coerced -- the tag can never inject terminal control into `tasks`.
#[cfg(test)]
mod dynrows_argv_tests {
    use super::dynrows::*;

    fn render(rows: &DynRows, row: usize) -> String {
        let mut out = Vec::new();
        rows.write_tasks_row(row, &mut |b| out.push(b));
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn live_row_renders_argv_tag() {
        let mut rows = DynRows::new();
        let r0 = rows.alloc_row().unwrap();
        rows.mark_live(r0, b"hello", b"foo bar");
        assert_eq!(
            render(&rows, r0),
            "  [0]  hello  tcb_slot=251  spawned  argv=\"foo bar\"\r\n"
        );
    }

    #[test]
    fn no_args_row_renders_no_tag() {
        let mut rows = DynRows::new();
        let r0 = rows.alloc_row().unwrap();
        rows.mark_live(r0, b"hello", b"");
        assert_eq!(
            render(&rows, r0),
            "  [0]  hello  tcb_slot=251  spawned\r\n"
        );
    }

    #[test]
    fn long_tail_truncates_with_ellipsis() {
        let mut rows = DynRows::new();
        let r0 = rows.alloc_row().unwrap();
        let tail = [b'x'; 30]; // > DYN_ARGV_TAG_MAX = 24
        rows.mark_live(r0, b"hello", &tail);
        let out = render(&rows, r0);
        assert!(out.contains("argv=\"xxxxxxxxxxxxxxxxxxxxxxxx...\""), "{out}");
    }

    #[test]
    fn nonprintable_bytes_coerced_to_question_marks() {
        let mut rows = DynRows::new();
        let r0 = rows.alloc_row().unwrap();
        rows.mark_live(r0, b"hello", b"a\x1b[31mb");
        let out = render(&rows, r0);
        assert!(out.contains("argv=\"a?[31mb\""), "{out}");
        assert!(!out.contains('\x1b'), "{out}");
    }

    #[test]
    fn tag_cleared_on_reuse() {
        let mut rows = DynRows::new();
        let r0 = rows.alloc_row().unwrap();
        rows.mark_live(r0, b"hello", b"foo bar");
        assert!(rows.begin_drain(r0, DYN_CAUSE_KILLED));
        assert!(rows.finish_drain(r0));
        rows.mark_live(r0, b"hello", b"");
        assert_eq!(
            render(&rows, r0),
            "  [0]  hello  tcb_slot=251  spawned\r\n"
        );
    }
}

/// Lane-03 round-3 `wait <idx>`: the join verb is a NON-BLOCKING
/// verdict probe the shell re-polls (SPAWN_OP_WAIT — the kernel's
/// single outstanding reply slot per server cannot park the caller
/// while other ops are serviced). `wait_verdict` is the state-machine
/// half: which rows are joinable, which refuse, which report RUNNING.
#[cfg(test)]
mod dynrows_wait_tests {
    use super::dynrows::*;

    /// A virgin FREE row has no generation to join — NO_TASK, the
    /// typed refusal spawn_op_wait maps to SPAWN_REPLY_NOT_RUNNING.
    /// This is the 'wait 9 / wait on never-spawned row' clean error.
    #[test]
    fn wait_verdict_no_task_on_virgin_row() {
        let rows = DynRows::new();
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_NO_TASK);
        assert_eq!(rows.wait_verdict(DYN_SPAWN_MAX - 1), WAIT_VERDICT_NO_TASK);
    }

    /// LIVE rows keep the poller going — RUNNING on a spawned row and
    /// RUNNING on a fault-PARKED one too: a parked thread is alive and
    /// resumable, not ended, so `wait` must keep polling (a `kill` on
    /// it still lands and produces the KILLED verdict).
    #[test]
    fn wait_verdict_running_on_live_and_faulted() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"hello", b"");
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_RUNNING);
        rows.note_faulted(0, 14, 0x4012_3456);
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_RUNNING,
            "fault-parked is alive, not ended — wait keeps polling");
    }

    /// The DRAINING edge is already the end: the thread is provably
    /// dead (the drain entry is what proved it), only cap cleanup is
    /// in flight — wait reports ENDED with the recorded cause instead
    /// of polling through the teardown. Both causes land identically.
    #[test]
    fn wait_verdict_ended_at_drain_edge() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"spawn_exit", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_EXITED));
        assert_eq!(rows.state(0), DYN_ROW_DRAINING);
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_ENDED,
            "mid-drain row already carries the verdict");
        assert_eq!(rows.last_cause(0), DYN_CAUSE_EXITED);

        rows.mark_live(1, b"hello", b"");
        assert!(rows.begin_drain(1, DYN_CAUSE_KILLED));
        assert_eq!(rows.wait_verdict(1), WAIT_VERDICT_ENDED);
        assert_eq!(rows.last_cause(1), DYN_CAUSE_KILLED);
    }

    /// `wait` on an already-reaped row returns instantly with the last
    /// status: FREE keeps the epitaph after finish_drain, so the
    /// verdict stays ENDED — never NO_TASK, never RUNNING. This is the
    /// scripted-gate 'wait on a dead row returns immediately' path.
    #[test]
    fn wait_verdict_ended_persists_on_reaped_row() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"spawn_exit", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_EXITED));
        assert!(rows.finish_drain(0));
        assert_eq!(rows.state(0), DYN_ROW_FREE);
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_ENDED);
        assert_eq!(rows.last_cause(0), DYN_CAUSE_EXITED);
        // Repeatable: a second `wait` reads the same epitaph.
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_ENDED);
    }

    /// A DEAD row (drain retry bound) reports ENDED with the recorded
    /// cause — the terminal verdict, never retired into a refusal.
    #[test]
    fn wait_verdict_ended_on_dead_row() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"doomed", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_KILLED));
        for _ in 0..DRAIN_RETRY_MAX {
            rows.note_reap_failure(0);
        }
        assert_eq!(rows.state(0), DYN_ROW_DEAD);
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_ENDED);
        assert_eq!(rows.last_cause(0), DYN_CAUSE_KILLED);
    }

    /// Wait joins the ROW, not a pinned generation: a respawn on the
    /// polled row clears the epitaph via mark_live, so a wait still
    /// inside its poll loop transitions ENDED -> RUNNING on the new
    /// generation rather than reporting a stale status.
    #[test]
    fn wait_verdict_respawn_rejoins_new_generation() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"spawn_exit", b"");
        assert!(rows.begin_drain(0, DYN_CAUSE_EXITED));
        assert!(rows.finish_drain(0));
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_ENDED);
        // A new generation claims the row mid-wait.
        rows.mark_live(0, b"hello", b"");
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_RUNNING);
        // ...and its own exit is what the wait ultimately joins.
        assert!(rows.begin_drain(0, DYN_CAUSE_KILLED));
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_ENDED);
        assert_eq!(rows.last_cause(0), DYN_CAUSE_KILLED);
        assert_eq!(rows.last_name(0), b"hello", "verdict is the NEW generation's");
    }

    /// Mixed table: each row's verdict is independent — a LIVE row
    /// stays RUNNING while a reaped neighbour reports ENDED and a
    /// virgin row refuses NO_TASK.
    #[test]
    fn wait_verdict_per_row_independence() {
        let mut rows = DynRows::new();
        rows.mark_live(0, b"hello", b"");
        rows.mark_live(1, b"spawn_exit", b"");
        assert!(rows.begin_drain(1, DYN_CAUSE_EXITED));
        assert!(rows.finish_drain(1));
        assert_eq!(rows.wait_verdict(0), WAIT_VERDICT_RUNNING);
        assert_eq!(rows.wait_verdict(1), WAIT_VERDICT_ENDED);
        assert_eq!(rows.wait_verdict(2), WAIT_VERDICT_NO_TASK);

    }
}

/// Lane-09 frame-untyped pool math (`init/src/frameut.rs`) — the shadow
/// model must equal the kernel's `UntypedMemory::retype` watermark
/// (align-then-bump, never reclaim) and `spawn_preflight` must refuse
/// exactly when the kernel would.
/// Lane-09 spawn-pool math (`init/src/frameut.rs`) — the shadow model
/// must equal the kernel's `UntypedMemory::retype` watermark BETWEEN
/// resets (align-then-bump, never piecemeal reclaim), `spawn_preflight`
/// must refuse exactly when the kernel would, the reset verdict must
/// map the syscall's return word exactly, and `note_reset` must resync
/// the shadow to a fresh 4 MiB.
#[cfg(test)]
mod frameut_tests {
    use super::frameut::*;

    /// The kernel's aligned carve (kernel/src/cap/untyped.rs):
    /// `aligned = (wm + size - 1) & !(size - 1); wm = aligned + size`.
    #[test]
    fn advance_mirrors_kernel_watermark() {
        // Fresh pool, first 4 KiB frame lands at offset 0.
        assert_eq!(advance(0, FRAME_BITS), 4096);
        // A 64 B endpoint carved at a frame-aligned watermark stays put.
        assert_eq!(advance(4096, ENDPOINT_BITS), 4096 + 64);
        // The NEXT frame pays the alignment gap to the 4 KiB boundary:
        // (4160 + 4095) & !4095 = 8192, then +4096 = 12288 - the 64 B
        // endpoint's padding is charged to the pool, never refunded.
        assert_eq!(advance(4160, FRAME_BITS), 12288);
        // TCB (2 KiB) aligns to its own boundary only — still valid
        // pool math, though row TCBs now charge slot 23, never this
        // pool.
        assert_eq!(advance(1, TCB_BITS), 2048 + 2048);
    }

    #[test]
    fn try_advance_refuses_at_pool_edge() {
        // Last whole frame fits exactly at the end.
        assert_eq!(try_advance(POOL_BYTES - 4096, FRAME_BITS), Some(POOL_BYTES));
        // One byte into the tail makes the next 4 KiB carve overflow.
        assert_eq!(try_advance(POOL_BYTES - 4095, FRAME_BITS), None);
        // A 64 B endpoint still fits in the same tail - landing on the
        // next 64 B boundary first (alignment applies to the endpoint
        // too), so the end is `advance(wm)`, not `wm + 64`.
        assert_eq!(
            try_advance(POOL_BYTES - 4095, ENDPOINT_BITS),
            Some(advance(POOL_BYTES - 4095, ENDPOINT_BITS))
        );
        // Full pool refuses everything.
        assert_eq!(try_advance(POOL_BYTES, ENDPOINT_BITS), None);
    }

    /// `spawn_component`'s resettable-pool carve sequence:
    /// CNode -> endpoint -> scratch -> pages. The row TCB is NOT in it:
    /// scheduler-pinned objects charge slot 23 so the pool can reset
    /// (see spawn_component's CPTR_FRAME_UNTYPED TCB arm).
    #[test]
    fn spawn_carve_sequence_excludes_tcb() {
        // CNode(12)@0 -> 4096; endpoint +64 = 4160; scratch frame
        // aligns 4160 -> 8192, +4096 = 12288.
        assert_eq!(spawn_end_watermark(0, 0), Some(12288));
        // +2 component pages: 12288 -> 16384 -> 20480.
        assert_eq!(spawn_end_watermark(0, 2), Some(20480));
        // No TCB carve exists at ANY point: the simulated end for a
        // warm row equals a cold row — the distinction lives on slot
        // 23 now, not this pool.
        // (2 KiB would sit at 0..2048 before the CNode if it were
        // charged: the CNode lands at 4096 here either way, so the
        // discriminating case is the TOTAL, not the order.)
        assert_eq!(spawn_end_watermark(0, 0), Some(12288));
    }

    /// The simulated spawn refuses exactly at the same watermark the
    /// kernel's InsufficientMemory would — preflight is a strict model.
    #[test]
    fn spawn_preflight_edge_matches_kernel_refusal() {
        let wm0 = POOL_BYTES - 17000;
        let end = spawn_end_watermark(wm0, 0).unwrap();
        assert!(end <= POOL_BYTES);
        // Room for exactly K more pages after that spawn - K+1 refuses.
        let k = (POOL_BYTES - end) / 4096;
        assert_eq!(spawn_end_watermark(wm0, k), Some(end + k * 4096));
        assert_eq!(spawn_end_watermark(wm0, k + 1), None);
        // And a spawn that cannot even place its first object refuses.
        assert_eq!(spawn_end_watermark(POOL_BYTES - 100, 0), None);
        assert_eq!(spawn_end_watermark(POOL_BYTES, 0), None);
    }

    /// THE between-resets contract this lane keeps: reaping a spawned
    /// row returns the OBJECTS but the watermark never retreats, so
    /// consecutive spawn/reap cycles drain a 4 MiB pool to a hard stop
    /// — the bound is total bytes, not concurrent rows.
    #[test]
    fn drain_between_resets_is_monotonic() {
        let mut wm = 0u64;
        let mut spawns = 0u64;
        while let Some(next) = spawn_end_watermark(wm, 0) {
            wm = next;
            spawns += 1;
        }
        // A hard bound exists and is byte-accounted, not row-accounted:
        // far more than DYN_SPAWN_MAX=4 successful spawns must be able
        // to drain the pool — reaping rows does not stop the drain.
        assert!(spawns > 4, "drain bound must exceed the row table");
        assert!(wm <= POOL_BYTES);
        assert!(wm > 0);
    }

    /// The cycle contract the reset adds: a zeroed watermark admits
    /// EXACTLY the same spawn count again — capacity returns whole
    /// (cycle-freed=pool-on-empty), never piecemeal.
    #[test]
    fn reset_cycle_restores_identical_capacity() {
        fn cycle_capacity(mut wm: u64) -> u64 {
            let mut spawns = 0u64;
            while let Some(next) = spawn_end_watermark(wm, 0) {
                wm = next;
                spawns += 1;
            }
            spawns
        }
        let cycle1 = cycle_capacity(0);
        // Cycle 2 models the post-reset pool: wm returns to 0, so the
        // capacity function sees the identical fresh pool.
        let cycle2 = cycle_capacity(0);
        assert_eq!(cycle1, cycle2);
        assert!(cycle1 > 4);
        // A partial pool — mid-generation — yields strictly less,
        // proving the drain is really consumed, not re-minted.
        let half = spawn_end_watermark(0, 0).unwrap() * 3;
        assert!(cycle_capacity(half) < cycle1);
    }

    /// Shadow sync: `note_carve` advances the atomic watermark exactly
    /// like the kernel; `note_reset` returns it to zero ONLY because
    /// the syscall reported the pool zeroed. One test owns the global
    /// shadow so the sequence is deterministic — this is also the only
    /// test that may touch `note_carve_for` (the multi-pool shadows
    /// share the same global cells; a second writer would race under
    /// libtest's parallel threads).
    #[test]
    fn shadow_carve_and_reset_sync() {
        // Carve a whole spawn (cnode+endpoint+scratch+2 pages) and the
        // shadow must equal the simulated end watermark.
        note_carve(CNODE_BITS);
        note_carve(ENDPOINT_BITS);
        note_carve(FRAME_BITS);
        note_carve(FRAME_BITS);
        note_carve(FRAME_BITS);
        assert_eq!(watermark(), spawn_end_watermark(0, 2).unwrap());
        assert_eq!(free_bytes(), POOL_BYTES - watermark());
        assert!(reset_worth_attempting());
        // The reported reset zeroes both sides.
        note_reset();
        assert_eq!(watermark(), 0);
        assert_eq!(free_bytes(), POOL_BYTES);
        assert!(!reset_worth_attempting());

        // ── r5 multi-pool: note_carve_for charges by source cptr ──
        use veridian_shared::slot_layout as slots;
        // A carve sourced from each tracked pool lands on exactly that
        // pool's shadow — and nowhere else.
        note_carve_for(slots::BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT, CNODE_BITS);
        assert_eq!(watermark_for(POOL_SPAWN), advance(0, CNODE_BITS));
        assert_eq!(watermark_for(POOL_FRAME), 0);
        assert_eq!(watermark_for(POOL_BOOTSTRAP), 0);
        // note_carve and note_carve_for agree on the spawn pool.
        note_carve(ENDPOINT_BITS);
        note_carve_for(
            slots::BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT,
            ENDPOINT_BITS,
        );
        assert_eq!(watermark(), watermark_for(POOL_SPAWN));
        // Frame pool: the row-TCB source is slot 23.
        note_carve_for(slots::BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT, TCB_BITS);
        assert_eq!(watermark_for(POOL_FRAME), advance(0, TCB_BITS));
        // Bootstrap: retype_notification's source is slot 1.
        note_carve_for(
            slots::BOOTSTRAP_ROOT_UNTYPED_SLOT,
            veridian_shared::syscall_abi::NOTIFICATION_SIZE_BITS,
        );
        assert!(watermark_for(POOL_BOOTSTRAP) > 0);
        // Agent pools aggregate across their slot families.
        note_carve_for(
            veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS[0],
            FRAME_BITS,
        );
        note_carve_for(
            veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS[3],
            FRAME_BITS,
        );
        assert_eq!(
            watermark_for(POOL_AGENT_MEM),
            advance(advance(0, FRAME_BITS), FRAME_BITS)
        );
        note_carve_for(
            veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS[1],
            FRAME_BITS,
        );
        assert_eq!(watermark_for(POOL_AGENT_IMG), advance(0, FRAME_BITS));
        // Untracked sources (slot-20 MMIO, slot-21 IoMem path) move
        // nothing.
        let before: u64 = (0..POOL_COUNT).map(watermark_for).sum();
        note_carve_for(20, FRAME_BITS);
        note_carve_for(21, FRAME_BITS);
        let after: u64 = (0..POOL_COUNT).map(watermark_for).sum();
        assert_eq!(before, after);
        // Capacities: singles are 4 MiB, aggregates sum their family.
        assert_eq!(pool_capacity(POOL_SPAWN), POOL_BYTES);
        assert_eq!(pool_capacity(POOL_FRAME), POOL_BYTES);
        assert_eq!(pool_capacity(POOL_BOOTSTRAP), POOL_BYTES);
        assert_eq!(
            pool_capacity(POOL_AGENT_MEM),
            POOL_BYTES
                * veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len() as u64
        );
        assert_eq!(
            pool_capacity(POOL_AGENT_IMG),
            POOL_BYTES
                * veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS.len() as u64
        );
        // free_for = capacity - watermark, saturating.
        assert_eq!(
            free_for(POOL_FRAME),
            pool_capacity(POOL_FRAME) - watermark_for(POOL_FRAME)
        );
        // Only the spawn pool resets: note_reset leaves the other
        // shadows monotonic, matching the kernel's per-pool reset.
        note_reset();
        assert_eq!(watermark_for(POOL_SPAWN), 0);
        assert!(watermark_for(POOL_FRAME) > 0);
        assert!(watermark_for(POOL_BOOTSTRAP) > 0);
        assert!(watermark_for(POOL_AGENT_MEM) > 0);
        assert!(watermark_for(POOL_AGENT_IMG) > 0);
    }

    /// `pool_index` is the pure source→pool map behind `note_carve_for`
    /// — no global state, safe to pin beside the single-owner test.
    #[test]
    fn pool_index_maps_every_ram_untyped() {
        use veridian_shared::slot_layout as slots;
        assert_eq!(
            pool_index(slots::BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT),
            Some(POOL_SPAWN)
        );
        assert_eq!(
            pool_index(slots::BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT),
            Some(POOL_FRAME)
        );
        assert_eq!(
            pool_index(slots::BOOTSTRAP_ROOT_UNTYPED_SLOT),
            Some(POOL_BOOTSTRAP)
        );
        for &s in veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.iter() {
            assert_eq!(pool_index(s), Some(POOL_AGENT_MEM));
        }
        for &s in veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS.iter() {
            assert_eq!(pool_index(s), Some(POOL_AGENT_IMG));
        }
        // Device-memory and arbitrary slots are untracked.
        assert_eq!(pool_index(20), None);
        assert_eq!(pool_index(21), None);
        assert_eq!(pool_index(0), None);
        assert_eq!(pool_index(999), None);
    }

    /// Verdict mapping: the syscall's return word has exactly three
    /// honest outcomes — a fourth names ABI drift and must surface as
    /// a failure, never a silent resync.
    #[test]
    fn reset_verdict_maps_syscall_word() {
        assert_eq!(reset_verdict(0), ResetVerdict::Reset);
        assert_eq!(
            reset_verdict(veridian_shared::syscall_abi::SYS_ERR_UNTYPED_BUSY),
            ResetVerdict::Busy
        );
        assert_eq!(reset_verdict(u64::MAX), ResetVerdict::Refused);
        assert_eq!(reset_verdict(1), ResetVerdict::Refused);
    }

    /// STACK_PAGES pins the loader's fixed 4-page main stack
    /// (loader.rs `let stack_pages = 4u64`) — the preflight count must
    /// not drift from the real spawn.
    #[test]
    fn stack_pages_match_loader() {
        assert_eq!(STACK_PAGES, 4);
    }

    /// Pool identity: order-10 of 4 KiB pages = 4 MiB, mirroring kernel
    /// FRAME_UNTYPED_ORDER.
    #[test]
    fn pool_size_is_order10_frames() {
        assert_eq!(POOL_BYTES, 1024 * 4096);
        assert_eq!(POOL_BITS, 22);
    }
}

/// LANE-09 r6 per-row spawn quota: the accounting math behind
/// `frameut::ROW_QUOTA_PAGES` + `loader.rs`'s preflight gate and the
/// dyn-rows epitaph the refusal leaves on `tasks`/`mem`. A refused
/// spawn is NOT a lifecycle edge — the row stays FREE and a later
/// successful claim clears the epitaph — which the pins below check
/// alongside the arithmetic itself.
#[cfg(test)]
mod quota_tests {
    use super::dynrows::*;
    use super::frameut::*;

    fn render(rows: &DynRows, row: usize) -> String {
        let mut out = Vec::new();
        rows.write_tasks_row(row, &mut |b| out.push(b));
        String::from_utf8(out).unwrap()
    }

    /// The cap is the pool's fair share of MAPPED pages across the
    /// dyn table: POOL_BYTES = 4 MiB = 1024 pages over
    /// DYN_SPAWN_MAX = 4 rows => 256 pages (1 MiB) per generation.
    /// Pin the arithmetic AND the constant so a future pool or
    /// table-size change refactors loudly.
    #[test]
    fn row_quota_is_pool_fair_share() {
        assert_eq!(POOL_BYTES, 4 * 1024 * 1024);
        assert_eq!(DYN_SPAWN_MAX, 4);
        assert_eq!(ROW_QUOTA_PAGES, 256);
        // 256 pages x 4 KiB = 1 MiB; four rows exactly cover the pool.
        assert_eq!(ROW_QUOTA_PAGES * 4096, 1024 * 1024);
        assert_eq!(
            ROW_QUOTA_PAGES * DYN_SPAWN_MAX as u64,
            POOL_BYTES / 4096
        );
    }

    /// The gate is `need <= cap`: a generation landing exactly on its
    /// fair share is admitted (the aggregate spawn_preflight remains
    /// the tighter bound once other rows hold pages). One page over
    /// refuses. The predicate is pure and total — u64::MAX input
    /// refuses rather than overflowing (fail-closed).
    #[test]
    fn quota_edge_is_inclusive_and_total() {
        assert!(quota_allows(0));
        assert!(quota_allows(1));
        assert!(quota_allows(ROW_QUOTA_PAGES - 1));
        assert!(quota_allows(ROW_QUOTA_PAGES));
        assert!(!quota_allows(ROW_QUOTA_PAGES + 1));
        assert!(!quota_allows(u64::MAX));
    }

    /// `need_pages` is the WHOLE mapped footprint — ELF PT_LOAD pages
    /// + STACK_PAGES + heap_pages + argv page — exactly the sum
    /// loader.rs's preflight computes. A cap on image pages alone
    /// would let a 1 MiB heap request slip under a 1-page image; pin
    /// the composite shape. DYN_HEAP_PAGES is 64 in main.rs (the live
    /// `run` grant).
    #[test]
    fn quota_counts_whole_footprint() {
        let heap = 64u64; // == DYN_HEAP_PAGES (init/src/main.rs)
        // memhog-shaped: 2 MiB .bss data segment ~= 514 PT_LOAD pages
        // + stack + heap = 582 -> over the 256 cap.
        let need = 514 + STACK_PAGES + heap;
        assert_eq!(need, 582);
        assert!(!quota_allows(need));
        // hello/fault_probe-shaped: 2 image pages + 4 + 64 = 70
        // pages -> admitted, with margin for argv.
        let need = 2 + STACK_PAGES + heap + 1;
        assert_eq!(need, 71);
        assert!(quota_allows(need));
        // Edge case: an image whose whole footprint lands exactly on
        // the cap is admitted; one page more refuses.
        let image = ROW_QUOTA_PAGES - STACK_PAGES - heap;
        let need = image + STACK_PAGES + heap;
        assert_eq!(need, ROW_QUOTA_PAGES);
        assert!(quota_allows(need));
        assert!(!quota_allows(need + 1));
    }

    /// A quota-refused spawn leaves a FREE row with a `quota-refused`
    /// epitaph carrying the rejected footprint — `last: memhog
    /// quota-refused need=581pg`. No state edge, no in_use move.
    #[test]
    fn quota_refusal_renders_free_row_epitaph() {
        let mut rows = DynRows::new();
        rows.note_quota_refused(1, b"memhog", 581);
        assert_eq!(rows.state(1), DYN_ROW_FREE);
        assert_eq!(rows.in_use(), 0);
        assert_eq!(rows.last_cause(1), DYN_CAUSE_QUOTA);
        assert_eq!(rows.quota_need(1), 581);
        assert_eq!(
            render(&rows, 1),
            "  [1]  (free)  last: memhog quota-refused need=581pg\r\n"
        );
    }

    /// A fresh claim clears the epitaph — the refused generation's
    /// history cannot linger on a live row.
    #[test]
    fn quota_epitaph_cleared_on_row_reuse() {
        let mut rows = DynRows::new();
        rows.note_quota_refused(2, b"memhog", 581);
        rows.mark_live(2, b"hello", b"");
        assert_eq!(rows.last_cause(2), DYN_CAUSE_NONE);
        assert_eq!(rows.quota_need(2), 0);
        let s = render(&rows, 2);
        assert!(s.contains("hello"));
        assert!(!s.contains("quota"));
    }

    /// The refusal is a spawn-time event, not an exit cause — it can
    /// never rewrite a non-FREE row's epitaph.
    #[test]
    fn quota_refusal_noop_on_live_row() {
        let mut rows = DynRows::new();
        rows.mark_live(1, b"hello", b"");
        rows.note_quota_refused(1, b"memhog", 581);
        assert_eq!(rows.state(1), DYN_ROW_LIVE);
        assert_ne!(rows.last_cause(1), DYN_CAUSE_QUOTA);
        assert_eq!(rows.quota_need(1), 0);
    }

    /// Wire-visible cause string pinned — what `tasks`/`mem` print.
    #[test]
    fn quota_cause_str_pinned() {
        assert_eq!(cause_str(DYN_CAUSE_QUOTA), "quota-refused");
    }

    /// Overflow/fail-closed pin: a hostile need computed from a
    /// wrapping u64 sum still lands on the refusal side — the gate
    /// compares `need <= cap` on u64, and the loader's `need_pages`
    /// sum cannot wrap because image_pages is bounded by elfplan
    /// (PT_LOAD count x page span under USER_SPACE_LIMIT) and
    /// heap_pages is caller-fixed 64. Show the boundary arithmetic is
    /// monotone: cap+1 through u64::MAX all refuse.
    #[test]
    fn quota_never_fails_open_on_extremes() {
        for need in [ROW_QUOTA_PAGES + 1, 1 << 40, u64::MAX - 1, u64::MAX] {
            assert!(!quota_allows(need), "need={} must refuse", need);
        }
    }
}


/// LANE-09 r7 growth-accounting seam (`DynRow::charged_pages`,
/// `try_charge`, `uncharge`) — the init-side ledger a growth verb
/// MUST keep so `mem`'s `mapped=N/256` sums to the kernel's
/// leaf-count truth once a post-spawn frame source exists. Nothing
/// can charge a row today (`vspace-map-anon` is dev-off and the
/// kernel arm is the only map site) — these tests pin the seam's
/// contract so the flip lands on verified bookkeeping, not new code.
#[cfg(test)]
mod map_anon_charge_tests {
    use super::dynrows::*;
    use super::frameut::*;

    /// The spawn commit IS the first charge: `note_mapped` seeds the
    /// ledger, so the charge equals the mapped footprint from the
    /// first live instant — a generation can never hold uncharged
    /// mapped pages.
    #[test]
    fn spawn_commit_seeds_the_charge() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"memhog2", b"");
        assert_eq!(rows.charged_pages(r), 0);
        rows.note_mapped(r, 71);
        assert_eq!(rows.charged_pages(r), 71);
        assert_eq!(rows.mapped_pages(r), 71, "spawn half of the ledger");
    }

    /// The growth gate mirrors the spawn gate: `charged + pages <=
    /// ROW_QUOTA_PAGES` admits (edge-inclusive), one page over
    /// refuses WITHOUT mutating — a refused map must never leave a
    /// phantom charge on the row.
    #[test]
    fn try_charge_admits_to_cap_then_refuses_cleanly() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"memhog2", b"");
        rows.note_mapped(r, 71);
        // 71 + 185 = 256: exactly the cap admits.
        assert!(rows.try_charge(r, ROW_QUOTA_PAGES - 71));
        assert_eq!(rows.charged_pages(r), ROW_QUOTA_PAGES);
        // One page past the cap refuses, ledger untouched.
        assert!(!rows.try_charge(r, 1));
        assert_eq!(rows.charged_pages(r), ROW_QUOTA_PAGES);
        // A bigger overshoot refuses identically.
        assert!(!rows.try_charge(r, 300));
        assert_eq!(rows.charged_pages(r), ROW_QUOTA_PAGES);
    }

    /// Fail-closed on arithmetic extremes: a hostile `pages` that
    /// would wrap the u64 ledger refuses instead of wrapping under
    /// the cap.
    #[test]
    fn try_charge_never_wraps_open() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"memhog2", b"");
        rows.note_mapped(r, 1);
        assert!(!rows.try_charge(r, u64::MAX));
        assert!(!rows.try_charge(r, u64::MAX - 1));
        assert_eq!(rows.charged_pages(r), 1);
    }

    /// `uncharge` is the rollback half: a charged-but-failed map
    /// returns its pages to the ledger headroom; saturation keeps a
    /// double-uncharge at 0 rather than wrapping below.
    #[test]
    fn uncharge_restores_headroom_and_saturates() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"memhog2", b"");
        rows.note_mapped(r, 70);
        assert!(rows.try_charge(r, 100));
        assert_eq!(rows.charged_pages(r), 170);
        rows.uncharge(r, 40);
        assert_eq!(rows.charged_pages(r), 130);
        // Over-release clamps at 0, never wraps.
        rows.uncharge(r, 1000);
        assert_eq!(rows.charged_pages(r), 0);
    }

    /// Charging is a LIVE-row operation: FREE rows (never spawned),
    /// DRAINING rows (generation dying), and reaped rows all refuse —
    /// a late grant can never resurrect or shadow a dead generation.
    #[test]
    fn charge_is_gated_on_live_rows_only() {
        let mut rows = DynRows::new();
        // FREE row refuses.
        assert!(!rows.try_charge(0, 10));
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"memhog2", b"");
        rows.note_mapped(r, 70);
        assert!(rows.begin_drain(r, DYN_CAUSE_EXITED));
        // DRAINING: the dead generation's charge reports 0 and
        // refuses new grants.
        assert!(!rows.try_charge(r, 10));
        assert_eq!(rows.charged_pages(r), 0);
        assert!(rows.finish_drain(r));
        // FREE again: still refused, still 0.
        assert!(!rows.try_charge(r, 10));
        assert_eq!(rows.charged_pages(r), 0);
    }

    /// Reuse hygiene: `mark_live` clears a stale charge so a new
    /// generation never inherits the old one's ledger.
    #[test]
    fn mark_live_resets_the_ledger() {
        let mut rows = DynRows::new();
        let r = rows.alloc_row().unwrap();
        rows.mark_live(r, b"memhog2", b"");
        rows.note_mapped(r, 70);
        assert!(rows.try_charge(r, 50));
        assert!(rows.begin_drain(r, DYN_CAUSE_KILLED));
        assert!(rows.finish_drain(r));
        rows.mark_live(r, b"hello", b"");
        assert_eq!(rows.charged_pages(r), 0);
        rows.note_mapped(r, 40);
        assert_eq!(rows.charged_pages(r), 40);
    }
}
