//! Host tests for the init loader's validated ELF64 `PT_LOAD` planner
//! (`init/src/elfplan.rs`), included by `#[path]` — the same code that
//! `spawn_agent`/`spawn_virtio_driver` run at ring 3 during boot.

#[path = "../../../src/elfplan.rs"]
pub mod elfplan;

#[path = "../../../src/execproto.rs"]
pub mod execproto;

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
mod execproto_tests {
    use super::execproto::*;

    fn run_msg(name: &[u8]) -> ([u64; 8], u64) {
        let mut words = [0u64; 8];
        words[0] = EXEC_CMD_RUN;
        let mut field = [0u64; EXEC_NAME_WORDS];
        pack_name_words(name, &mut field);
        words[1..=EXEC_NAME_WORDS].copy_from_slice(&field);
        (words, EXEC_MSG_WORDS)
    }

    #[test]
    fn accepts_simple_names() {
        for name in [b"hello".as_slice(), b"a", b"my-prog_2", b"x.elf", b"A9._-z"] {
            assert!(
                validate_program_name(name).is_ok(),
                "name {name:?} must be accepted"
            );
        }
    }

    #[test]
    fn rejects_bad_names() {
        // Empty and oversized.
        assert_eq!(validate_program_name(b""), Err(EXEC_ERR_BAD_NAME));
        assert_eq!(
            validate_program_name(&[b'a'; EXEC_MAX_NAME + 1]),
            Err(EXEC_ERR_BAD_NAME)
        );
        // Charset violations (whitespace, separators, shell metachars,
        // NUL, high-bit bytes).
        for name in [
            b"a b".as_slice(),
            b"a/b".as_slice(),
            b"a\\b".as_slice(),
            b"a\tb".as_slice(),
            b"a;b".as_slice(),
            b"a\0b".as_slice(),
            &[0xC3, 0xA9][..],
            b"hello.elf\n".as_slice(),
        ] {
            assert_eq!(
                validate_program_name(name),
                Err(EXEC_ERR_BAD_NAME),
                "name {name:?} must be rejected"
            );
        }
        // Traversal forms.
        for name in [b"..".as_slice(), b"a..b", b"..elf", b"x..", b"."] {
            assert_eq!(
                validate_program_name(name),
                Err(EXEC_ERR_BAD_NAME),
                "name {name:?} must be rejected"
            );
        }
        // Boundary: exactly EXEC_MAX_NAME is legal, one more is not.
        assert!(validate_program_name(&[b'a'; EXEC_MAX_NAME]).is_ok());
    }

    #[test]
    fn filename_gets_elf_suffix() {
        let mut buf = [0u8; EXEC_FILENAME_CAP];
        let n = build_filename(b"hello", &mut buf).unwrap();
        assert_eq!(&buf[..n], b"hello.elf");
        // Already suffixed names are used as-is.
        let n = build_filename(b"vfs_server.elf", &mut buf).unwrap();
        assert_eq!(&buf[..n], b"vfs_server.elf");
        // Suffix-like but not .elf gets the full extension appended.
        let n = build_filename(b"x.elff", &mut buf).unwrap();
        assert_eq!(&buf[..n], b"x.elff.elf");
    }

    #[test]
    fn pack_unpack_roundtrip() {
        for name in [b"hello".as_slice(), b"a", b"registry", b"my-prog_2.elf"] {
            let (words, len) = run_msg(name);
            let mut buf = [0u8; EXEC_NAME_WORDS * 8];
            let got = unpack_name_words(&words, len, &mut buf).unwrap();
            assert_eq!(got, name);
        }
    }

    #[test]
    fn unpack_rejects_protocol_deviations() {
        let mut buf = [0u8; EXEC_NAME_WORDS * 8];
        // Wrong length (short and long).
        let (words, _) = run_msg(b"hello");
        for bad_len in [0u64, 1, 7, 9, u64::MAX] {
            assert_eq!(
                unpack_name_words(&words, bad_len, &mut buf),
                Err(EXEC_ERR_PROTOCOL),
                "length {bad_len} must reject"
            );
        }
        // Wrong command word.
        let (mut words, len) = run_msg(b"hello");
        words[0] = 0xDEAD;
        assert_eq!(
            unpack_name_words(&words, len, &mut buf),
            Err(EXEC_ERR_PROTOCOL)
        );
        // Valid envelope carrying an illegal name → BAD_NAME (not PROTOCOL).
        let (words, len) = run_msg(b"a/b");
        assert_eq!(
            unpack_name_words(&words, len, &mut buf),
            Err(EXEC_ERR_BAD_NAME)
        );
    }

    #[test]
    fn reply_encoding_roundtrip() {
        assert_eq!(decode_reply(reply_ok(17)), Ok(17));
        assert_eq!(decode_reply(reply_err(EXEC_ERR_NOT_FOUND)), Err(4));
        // The error bit can never alias a real TID (tids are small
        // indices, far below bit 63).
        assert_eq!(decode_reply(reply_ok(0)), Ok(0));
        assert_eq!(decode_reply(u64::MAX), Err(u64::MAX & !EXEC_REPLY_ERR_BIT));
    }

    #[test]
    fn bank_window_math_stays_in_bounds() {
        // Every bank window must live inside the 1100..1199 gap: above
        // the console rodata window (ends 1093) and below the
        // test-registry rodata staging at 1200 — the audit invariant
        // behind the slot choice (the nominal agent frame windows
        // 1500+/2500+ are off-limits: llm grows through 2100).
        for idx in 0..EXEC_BANK_SLOTS {
            let base = exec_bank_slot_base(idx);
            assert!(base >= 1100);
            assert!(base + EXEC_BANK_STRIDE <= 1200);
        }
        // Child frame budget: scratch/endpoint/tcb/cnode caps live below
        // EXEC_OFF_FRAME_BASE, frames above it inside the stride.
        assert_eq!(
            EXEC_OFF_FRAME_BASE + exec_frame_budget(),
            EXEC_BANK_STRIDE
        );
        // A child stack always fits inside the frame budget with room
        // for at least a page of code.
        assert!(exec_frame_budget() > EXEC_STACK_PAGES);
    }

    #[test]
    fn required_pages_counts_stack() {
        let counts = [2u64, 1].into_iter();
        assert_eq!(exec_required_pages(counts), 2 + 1 + EXEC_STACK_PAGES);
    }

    // -- Lane-11 teardown: exit notify + bank lifecycle -----------------

    fn exit_msg() -> ([u64; 8], u64) {
        let mut words = [0u64; 8];
        words[0] = EXEC_CMD_EXIT;
        (words, EXEC_EXIT_MSG_WORDS)
    }

    #[test]
    fn exit_request_dispatch_gate() {
        // Exactly one shape is an exit notify: length 1 + cmd EXIT.
        let (words, len) = exit_msg();
        assert!(is_exit_request(&words, len));
        // RUN-shaped messages never match, and vice versa the RUN
        // decoder still rejects the EXIT shape as a protocol deviation.
        let (run_words, run_len) = run_msg(b"hello");
        assert!(!is_exit_request(&run_words, run_len));
        let mut buf = [0u8; EXEC_NAME_WORDS * 8];
        assert_eq!(
            unpack_name_words(&words, len, &mut buf),
            Err(EXEC_ERR_PROTOCOL)
        );
        // Wrong length on the EXIT command is a protocol deviation too.
        assert!(!is_exit_request(&words, EXEC_MSG_WORDS));
        // A length-1 message with any other command is not an exit.
        let mut other = [0u64; 8];
        other[0] = EXEC_CMD_RUN;
        assert!(!is_exit_request(&other, EXEC_EXIT_MSG_WORDS));
        other[0] = 0xDEAD;
        assert!(!is_exit_request(&other, EXEC_EXIT_MSG_WORDS));
    }

    #[test]
    fn bank_table_claim_seal_exit_reap_cycle() {
        let mut t = ExecBankTable::new();
        // All windows start FREE.
        assert_eq!(t.claim(), Some(0));
        assert_eq!(t.state(0), EXEC_BANK_LIVE);
        t.seal_live(0, 33, 6);
        assert_eq!(t.live_bank_for_tid(33), Some(0));
        assert!(t.tcb_provisioned(0));

        // Exit notify flips LIVE -> DRAINING, tid-keyed.
        assert!(t.begin_exit(0));
        assert_eq!(t.state(0), EXEC_BANK_DRAINING);
        // A goodbye for a non-LIVE bank is refused (double goodbye /
        // stale tid) — fail closed.
        assert!(!t.begin_exit(0));
        assert_eq!(t.live_bank_for_tid(33), None);

        // Reap frees the window; the TCB object stays provisioned.
        t.finish_reap(0);
        assert_eq!(t.state(0), EXEC_BANK_FREE);
        assert_eq!(t.tid(0), 0);
        assert_eq!(t.frames_used(0), 0);
        assert!(t.tcb_provisioned(0));

        // The same window claims a fresh generation — slot reuse.
        assert_eq!(t.claim(), Some(0));
    }

    #[test]
    fn bank_table_fill_then_reuse_order() {
        let mut t = ExecBankTable::new();
        // Fill every window — the old lifetime cap is now a *live* cap.
        let claimed: Vec<usize> = (0..EXEC_BANK_SLOTS)
            .map(|_| t.claim().expect("window"))
            .collect();
        assert_eq!(claimed, vec![0, 1, 2, 3]);
        assert_eq!(t.claim(), None);
        for (i, &b) in claimed.iter().enumerate() {
            t.seal_live(b, 100 + i as u64, 8);
        }
        // Free only bank 1 via exit+reap; the next claim lands there.
        assert!(t.begin_exit(t.live_bank_for_tid(101).unwrap()));
        t.finish_reap(1);
        assert_eq!(t.claim(), Some(1));
        assert_eq!(t.claim(), None);
    }

    #[test]
    fn bank_table_abort_paths() {
        let mut t = ExecBankTable::new();
        let b = t.claim().unwrap();
        // Clean abort (no bound thread) frees the window.
        t.abort_claim(b, false);
        assert_eq!(t.state(b), EXEC_BANK_FREE);
        // Bound-thread-left abort quarantines to DRAINING — a live bound
        // thread can never satisfy the reap probe, so the window stays
        // closed until the kernel says otherwise.
        let b = t.claim().unwrap();
        t.seal_live(b, 55, 3);
        t.abort_claim(b, true);
        assert_eq!(t.state(b), EXEC_BANK_DRAINING);
        // Probe reports dead → reap frees (window returns clean).
        t.finish_reap(b);
        assert_eq!(t.state(b), EXEC_BANK_FREE);
    }

    #[test]
    fn bank_table_tid_zero_never_matches() {
        let mut t = ExecBankTable::new();
        let b = t.claim().unwrap();
        // A claimed-but-unsealed bank (tid still 0) must not match an
        // exit notify — there is no child to retire.
        assert_eq!(t.live_bank_for_tid(0), None);
        assert!(!t.begin_exit(b));
    }

    // -- Lane-11 kill/fault/silent-death transitions ----------------------

    #[test]
    fn fault_report_dispatch_gate() {
        // Exception vectors 0..=31 are fault-report shaped; the exec
        // request label and every other label family are not.
        assert!(is_fault_report(0));
        assert!(is_fault_report(13)); // #GP
        assert!(is_fault_report(14)); // #PF
        assert!(is_fault_report(FAULT_VECTOR_MAX));
        assert!(!is_fault_report(32));
        assert!(!is_fault_report(EXEC_REQ_LABEL));
        assert!(!is_fault_report(u64::MAX));
    }

    #[test]
    fn bank_table_fault_drains_and_reaps() {
        let mut t = ExecBankTable::new();
        let b = t.claim().unwrap();
        t.seal_live(b, 77, 6);
        // A kernel fault report for the bank's own tid: the child is
        // parked Faulted and owes a TCB_DELETE — DRAINING + kill armed.
        assert_eq!(t.live_bank_for_tid(77), Some(b));
        assert!(t.begin_fault(b));
        assert_eq!(t.state(b), EXEC_BANK_DRAINING);
        assert!(t.kill_pending(b));
        // A second report for the same bank refuses (not LIVE anymore).
        assert!(!t.begin_fault(b));
        // The delete lands (sweep retry); the probe then reaps clean.
        t.clear_kill_pending(b);
        assert!(!t.kill_pending(b));
        t.finish_reap(b);
        assert_eq!(t.state(b), EXEC_BANK_FREE);
        assert!(!t.kill_pending(b));
        // The window is immediately reclaimable.
        assert_eq!(t.claim(), Some(b));
        // finish_reap also clears a still-armed kill defensively.
        let c = t.claim().unwrap();
        t.seal_live(c, 90, 2);
        assert!(t.begin_fault(c));
        t.finish_reap(c);
        assert!(!t.kill_pending(c));
    }

    #[test]
    fn bank_table_silent_death_reaps_live_bank() {
        let mut t = ExecBankTable::new();
        let b = t.claim().unwrap();
        t.seal_live(b, 41, 4);
        // Third-party kill: bound thread vanished, no goodbye. The
        // sweep's LIVE probe drains it — the window still returns FREE.
        assert!(t.silent_exit(b));
        assert_eq!(t.state(b), EXEC_BANK_DRAINING);
        t.finish_reap(b);
        assert_eq!(t.state(b), EXEC_BANK_FREE);
        assert_eq!(t.tid(b), 0);
        assert_eq!(t.claim(), Some(b));
    }

    #[test]
    fn bank_table_foreign_fault_report_never_nominates() {
        let mut t = ExecBankTable::new();
        let b = t.claim().unwrap();
        t.seal_live(b, 55, 3);
        // A fault report must name a LIVE bank's recorded tid — a
        // foreign tid finds no bank and nothing drains (the server
        // falls through to the protocol-error path).
        assert_eq!(t.live_bank_for_tid(999), None);
        assert_eq!(t.state(b), EXEC_BANK_LIVE);
        // And tid=0 (never a valid sender) matches nothing.
        assert_eq!(t.live_bank_for_tid(0), None);
    }
}
